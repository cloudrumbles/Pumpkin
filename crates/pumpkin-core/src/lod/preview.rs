//! Independent bounded pull service for provisional terrain. This deliberately
//! does not use the full-chunk ticket system or its acknowledgement ledger.

use crate::entity::{EntityBase, player::Player};
use crate::net::ClientPlatform;
use pumpkin_protocol::java::client::play::CCustomPayload;
use pumpkin_world::generation::{
    density_surface::{preview_scope, sample_batch, sample_regions},
    distant_batch::{self, Request, Response, ScopeResponse, Unavailable},
    distant_region,
};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::sync::{Arc, OnceLock};
use tokio::sync::Semaphore;

// Separate global worker limit, even with multiple worlds or players.
// A permit covers sampling through response enqueue, including cancellations.
static WORKERS: Semaphore = Semaphore::const_new(2);

// Compute the executable fingerprint once, on a bounded blocking worker.
// On Linux, /proc/self/exe identifies the running inode even if its pathname
// has been replaced. An inaccessible executable fails closed.
fn build_fingerprint() -> Result<[u8; 32], String> {
    static BUILD: OnceLock<Result<[u8; 32], String>> = OnceLock::new();
    BUILD
        .get_or_init(|| {
            #[cfg(target_os = "linux")]
            let path = std::path::PathBuf::from("/proc/self/exe");
            #[cfg(not(target_os = "linux"))]
            let path = std::env::current_exe().map_err(|e| e.to_string())?;
            let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
            let mut hash = Sha256::new();
            let mut buffer = vec![0u8; 256 * 1024];
            loop {
                let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
                if count == 0 {
                    break;
                }
                hash.update(&buffer[..count]);
            }
            Ok(hash.finalize().into())
        })
        .clone()
}

pub(super) fn receive_scope(player: &Arc<Player>, data: &[u8]) {
    receive_scope_on(
        player,
        data,
        distant_batch::SCOPE_REQUEST,
        distant_batch::SCOPE_RESPONSE,
    );
}

pub(super) fn receive_region_scope(player: &Arc<Player>, data: &[u8]) {
    receive_scope_on(
        player,
        data,
        distant_region::SCOPE_REQUEST,
        distant_region::SCOPE_RESPONSE,
    );
}

fn receive_scope_on(
    player: &Arc<Player>,
    data: &[u8],
    request_channel: &'static str,
    response_channel: &'static str,
) {
    let epoch = match distant_batch::decode_scope_request(data) {
        Ok(epoch) => epoch,
        Err(error) => {
            super::disconnect(player, &format!("{request_channel}: {error}"));
            return;
        }
    };
    let ClientPlatform::Java(_) = player.client.as_ref() else {
        return;
    };
    let Ok(permit) = WORKERS.try_acquire() else {
        return;
    }; // client may retry
    let world = player.world();
    let Some(server) = world.server.upgrade() else {
        return;
    };
    let generator = world.level.world_gen();
    let player = player.clone();
    server.runtime.spawn(async move {
        let scope = match tokio::task::spawn_blocking({
            let generator = generator.clone();
            move || build_fingerprint().map(|build| preview_scope(&generator, build))
        })
        .await
        {
            Ok(Ok(scope)) => scope,
            error => {
                tracing::error!("preview identity unavailable: {error:?}");
                None
            }
        };
        if Arc::ptr_eq(&world, &player.world())
            && Arc::ptr_eq(&generator, &world.level.world_gen())
            && let ClientPlatform::Java(client) = player.client.as_ref()
            && !client.is_closed()
        {
            client
                .enqueue_client_packet(&CCustomPayload::new(
                    response_channel,
                    &ScopeResponse { epoch, scope }.encode(),
                ))
                .await;
        }
        drop(permit);
    });
}

pub(super) fn receive(player: &Arc<Player>, data: &[u8]) {
    let request = match Request::decode(data) {
        Ok(request) => request,
        Err(error) => {
            super::disconnect(player, &format!("{}: {error}", distant_batch::REQUEST));
            return;
        }
    };
    let ClientPlatform::Java(client) = player.client.as_ref() else {
        return;
    };
    let centre = player.get_entity().chunk_pos.load();
    // Requests can race player movement; reject and let the client replan.
    if !request
        .tiles()
        .iter()
        .all(|tile| tile.within((centre.x, centre.y), 512))
    {
        client.try_send_packet(&CCustomPayload::new(
            distant_batch::RESPONSE,
            &Response::unavailable(&request, Unavailable::Stale).encode(),
        ));
        return;
    }
    let Ok(permit) = WORKERS.try_acquire() else {
        client.try_send_packet(&CCustomPayload::new(
            distant_batch::RESPONSE,
            &Response::unavailable(&request, Unavailable::Busy).encode(),
        ));
        return;
    };
    let world = player.world();
    let Some(server) = world.server.upgrade() else {
        return;
    };
    let generator = world.level.world_gen();
    let player = player.clone();
    server.runtime.spawn(async move {
        let task_generator = generator.clone();
        let task_request = request.clone();
        let result = tokio::task::spawn_blocking(move || match build_fingerprint() {
            Ok(build) => sample_batch(&task_generator, &task_request, build),
            Err(error) => {
                tracing::error!("preview identity unavailable: {error}");
                Response::unavailable(&task_request, Unavailable::Failed)
            }
        })
        .await;
        let response = match result {
            Ok(response) => response,
            Err(error) => {
                tracing::error!("height tile sampling worker failed: {error}");
                Response::unavailable(&request, Unavailable::Failed)
            }
        };
        // A changed world or generator instance invalidates in-flight work.
        // The echoed request epoch protects the client's dimension transition
        // even when the transition occurs after this check.
        if Arc::ptr_eq(&world, &player.world())
            && Arc::ptr_eq(&generator, &world.level.world_gen())
            && let ClientPlatform::Java(client) = player.client.as_ref()
            && !client.is_closed()
        {
            client
                .enqueue_client_packet(&CCustomPayload::new(
                    distant_batch::RESPONSE,
                    &response.encode(),
                ))
                .await;
        }
        drop(permit);
    });
}

pub(super) fn receive_regions(player: &Arc<Player>, data: &[u8]) {
    let request = match distant_region::Request::decode(data) {
        Ok(request) => request,
        Err(error) => {
            super::disconnect(player, &format!("{}: {error}", distant_region::REQUEST));
            return;
        }
    };
    let ClientPlatform::Java(client) = player.client.as_ref() else {
        return;
    };
    let centre = player.get_entity().chunk_pos.load();
    // Requests can race player movement; reject and let the client replan.
    if !request
        .regions()
        .iter()
        .all(|tile| tile.within((centre.x, centre.y), 512))
    {
        client.try_send_packet(&CCustomPayload::new(
            distant_region::RESPONSE,
            &distant_region::Response::unavailable(&request, distant_region::Unavailable::Stale)
                .encode(),
        ));
        return;
    }
    let Ok(permit) = WORKERS.try_acquire() else {
        client.try_send_packet(&CCustomPayload::new(
            distant_region::RESPONSE,
            &distant_region::Response::unavailable(&request, distant_region::Unavailable::Busy)
                .encode(),
        ));
        return;
    };
    let world = player.world();
    let Some(server) = world.server.upgrade() else {
        return;
    };
    let generator = world.level.world_gen();
    let player = player.clone();
    server.runtime.spawn(async move {
        let task_generator = generator.clone();
        let task_request = request.clone();
        let result = tokio::task::spawn_blocking(move || match build_fingerprint() {
            Ok(build) => sample_regions(&task_generator, &task_request, build),
            Err(error) => {
                tracing::error!("preview identity unavailable: {error}");
                distant_region::Response::unavailable(
                    &task_request,
                    distant_region::Unavailable::Failed,
                )
            }
        })
        .await;
        let response = match result {
            Ok(response) => response,
            Err(error) => {
                tracing::error!("height region sampling worker failed: {error}");
                distant_region::Response::unavailable(&request, distant_region::Unavailable::Failed)
            }
        };
        let centre = player.get_entity().chunk_pos.load();
        let response = if request
            .regions()
            .iter()
            .all(|region| region.within((centre.x, centre.y), 512))
        {
            response
        } else {
            distant_region::Response::unavailable(&request, distant_region::Unavailable::Stale)
        };
        if Arc::ptr_eq(&world, &player.world())
            && Arc::ptr_eq(&generator, &world.level.world_gen())
            && let ClientPlatform::Java(client) = player.client.as_ref()
            && !client.is_closed()
        {
            client
                .enqueue_client_packet(&CCustomPayload::new(
                    distant_region::RESPONSE,
                    &response.encode(),
                ))
                .await;
        }
        drop(permit);
    });
}
