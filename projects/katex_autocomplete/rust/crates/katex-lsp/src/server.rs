//! The lifecycle state machine, the loop, dispatch, the panic guard and the
//! debounce (design sections 5 and 9.1).

use lsp_server::{Connection, Message};

use crate::Exit;

/// Runs the server until `exit` or until the client's end closes.
///
/// Stub: it only waits for one of the two. `connection` is dropped on return.
#[allow(clippy::needless_pass_by_value)] // Dropping it ends the writer thread.
pub(crate) fn serve(connection: Connection) -> Exit {
    for message in &connection.receiver {
        if matches!(message, Message::Notification(note) if note.method == "exit") {
            return Exit::NoShutdown;
        }
    }
    Exit::Eof
}
