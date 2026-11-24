//! Calling a computer back through a connection it keeps parked here
//! (`park`): the same handshake and checks as a direct call, inside it.

use super::Shared;
use super::client::{Connection, NotThePairedComputer};
use super::handshake::{Route, handshake};
use crate::model::{InstanceId, Peer};

impl Connection {
    /// For pairing: through a connection the computer `id`, listed as
    /// `name`, keeps open here. None when it keeps none.
    pub async fn call_back(
        shared: &Shared,
        id: InstanceId,
        name: &str,
    ) -> Option<anyhow::Result<Connection>> {
        let (stream, from) = shared.parked.take(shared, id, None).await?;
        let route = Route::CalledBack { name, from };
        let conn = match handshake(stream, route, shared, None).await {
            Ok(conn) if conn.peer_id != id => Err(anyhow::anyhow!(
                "{} answered through the connection {name} keeps open here. Try again.",
                conn.peer_name
            )),
            other => other,
        };
        Some(conn)
    }

    /// Like `open_peer`, through a connection the paired computer keeps open
    /// here. None when it keeps none.
    pub async fn call_back_peer(
        shared: &Shared,
        expected: &Peer,
    ) -> Option<anyhow::Result<Connection>> {
        let fingerprint = Some(expected.fingerprint.as_str());
        let (stream, from) = shared.parked.take(shared, expected.id, fingerprint).await?;
        let name = expected.name.as_str();
        let conn = match handshake(
            stream,
            Route::CalledBack { name, from },
            shared,
            Some(expected),
        )
        .await
        {
            Ok(conn) if !conn.is(expected) => {
                let route = Route::CalledBack { name, from };
                Err(NotThePairedComputer::instead_of(expected, &route).into())
            }
            other => other,
        };
        Some(conn)
    }
}
