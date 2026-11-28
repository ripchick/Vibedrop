//! Command-line control, portable mode and the new library metadata.

use std::ffi::OsString;
use vibedrop::errors::ProtocolError;
use vibedrop::paths::AppPaths;
use vibedrop::protocol::{command_uri, parse_uri, ControlCommand, ProtocolCommand};

fn control(uri: &str) -> ControlCommand {
    match parse_uri(uri).expect("command parses") {
        ProtocolCommand::Control(c) => c,
        ProtocolCommand::Play { .. } => panic!("expected a control command"),
    }
}

#[test]
fn control_commands_round_trip() {
    let cases = [
        ControlCommand::PlaySound("Мой звук 1".to_string()),
        ControlCommand::Stop,
        ControlCommand::Volume(42),
        ControlCommand::Next,
        ControlCommand::Previous,
        ControlCommand::ToggleMic,
    ];
    for command in cases {
        assert_eq!(control(&command_uri(&command)), command);
    }
}

#[test]
fn bad_control_arguments_are_rejected() {
    assert!(matches!(
        parse_uri("vibedrop://command/volume/101"),
        Err(ProtocolError::InvalidTargetUrl(_))
    ));
    assert!(matches!(
        parse_uri("vibedrop://command/play"),
        Err(ProtocolError::MissingUrl)
    ));
    assert!(matches!(
        parse_uri("vibedrop://command/delete"),
        Err(ProtocolError::UnsupportedCommand(_))
    ));
}

#[test]
fn portable_flag_is_detected() {
    assert!(!AppPaths::has_portable_flag(Vec::<OsString>::new()));
    let args: Vec<OsString> = ["vibedrop", "play", "hi", "--portable"]
        .iter()
        .map(OsString::from)
        .collect();
    assert!(AppPaths::has_portable_flag(args));
    assert!(AppPaths::portable_root(std::path::Path::new("C:/apps/vibedrop.exe")).ends_with("VibeDrop-data"));
}
