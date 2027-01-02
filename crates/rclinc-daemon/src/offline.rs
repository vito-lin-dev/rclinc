//! Answers while no daemon is running, from the files alone.

use anyhow::Context;
use rclinc_client::{Request, Response};
use rclinc_core::{Action, Command, CommandError, Engine, Input, Severity};
use rclinc_node::{DataDir, now, report};

/// Answers requests that need nothing but the engine.
fn answer_from_engine(engine: &Engine, request: &Request) -> Response {
    match request {
        Request::Id => Response::Id(engine.id()),
        Request::Status => Response::Status(Box::new(report::status(engine, None))),
        Request::Peers => Response::Peers(report::peers(engine)),
        // The history lives in the daemon's memory.
        Request::History { .. }
        | Request::Thumbnail(_)
        | Request::Addresses
        | Request::Events
        | Request::Command(_)
        | Request::PairStart
        | Request::PairStatus
        | Request::PairStop
        | Request::PairJoin { .. }
        | Request::Accept { .. }
        | Request::JoinProblem
        | Request::Stop
        | Request::Diagnose
        | Request::TakeOverNotices { .. }
        | Request::Subscribe { .. } => {
            Response::Failed("the daemon is not running; start it with `rclinc daemon`".to_owned())
        }
    }
}

/// Handles a request while no daemon is running, working on the files only.
pub(crate) fn answer_offline(data_dir: &DataDir, request: Request) -> anyhow::Result<Response> {
    let key = data_dir.load_or_create_key()?;
    let state = data_dir.load_state(&key)?;
    let mut engine = Engine::new(key, state).context("the state file is inconsistent")?;
    // Saved by whatever saves the state next.
    engine.handle(Input::TimeIs(now()));
    match request {
        Request::Status => {
            engine.set_direction(data_dir.load_config()?.sync.direction);
            Ok(answer_from_engine(&engine, &Request::Status))
        }
        Request::Command(Command::Push(_) | Command::Copy(_)) => {
            Ok(answer_from_engine(&engine, &Request::Events))
        }
        Request::Command(command) => Ok(match execute_offline(data_dir, &mut engine, command)? {
            Ok(()) => Response::Done,
            Err(error) => Response::Failed(error.to_string()),
        }),
        request => Ok(answer_from_engine(&engine, &request)),
    }
}

fn execute_offline(
    data_dir: &DataDir,
    engine: &mut Engine,
    command: Command,
) -> anyhow::Result<Result<(), CommandError>> {
    let actions = match engine.execute(command) {
        Ok(actions) => actions,
        Err(error) => return Ok(Err(error)),
    };
    for action in actions {
        match action {
            Action::SaveState => data_dir.save_state(&engine.persistent_state())?,
            Action::Event(event) if event.severity() == Severity::Warning => {
                tracing::warn!("{event}");
            }
            // There are no connections and there is no clipboard; members learn
            // about the change when the daemon connects.
            _ => {}
        }
    }
    Ok(Ok(()))
}
