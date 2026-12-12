//! Company lookup by tax number.
//!
//! One component on the `attricat:host@1.2.0` ABI (`outcome-extension`
//! world). Only its commands do anything:
//!
//! - `propose-company`: the form assists' command ([`assist`]).
//! - `fill-record-action`: the **Fill from register** record action
//!   ([`action`]).
//!
//! Both ask a register through [`lookup`]. The world also exports event
//! handling and operations, which this extension declares none of.

wit_bindgen::generate!({
    path: "wit",
    world: "outcome-extension",
});

attricat_extension::host!(attricat::host::api);

mod action;
mod assist;
mod lookup;

use attricat::host::api::Event;
use attricat::host::outcomes::Failure;
use exports::attricat::host::{
    command_handler::{CommandRequest, CommandResponse},
    deferrable_operations::{BatchOutcome, OperationRequest},
    event_handler::Delivery,
};

/// The `handler` of the form assists' command in the manifest.
const PROPOSE_COMMAND: &str = "propose-company";
/// The `handler` of the record action's command in the manifest.
const FILL_COMMAND: &str = "fill-record-action";

/// Best-effort logging; a log failure never fails the work.
fn log(level: &str, message: &str) {
    let _ = attricat::host::api::log(level, message);
}

struct Extension;

impl exports::attricat::host::command_handler::Guest for Extension {
    fn handle_command(request: CommandRequest) -> Result<CommandResponse, String> {
        let payload = match request.handler.as_str() {
            PROPOSE_COMMAND => assist::propose(&request.payload)?,
            FILL_COMMAND => action::fill(&request.payload)?,
            other => return Err(format!("unknown command {other}")),
        };
        Ok(CommandResponse { payload })
    }
}

impl exports::attricat::host::event_handler::Guest for Extension {
    fn handle_event(_event: Event, _delivery: Delivery) -> Result<(), Failure> {
        Ok(())
    }
}

impl exports::attricat::host::deferrable_operations::Guest for Extension {
    fn prepare(request: OperationRequest) -> Result<String, String> {
        Err(format!("unknown operation {}", request.operation_id))
    }

    fn start(_request: OperationRequest) -> Result<String, String> {
        Ok("started".into())
    }

    fn process_batch(request: OperationRequest) -> Result<BatchOutcome, Failure> {
        Err(Failure::Fault(format!(
            "unknown operation {}",
            request.operation_id
        )))
    }

    fn checkpoint(_request: OperationRequest) -> Result<(), String> {
        Ok(())
    }

    fn finish(_request: OperationRequest) -> Result<(), String> {
        Ok(())
    }

    fn cancel(_request: OperationRequest) -> Result<(), String> {
        Ok(())
    }
}

export!(Extension);
