use crate::model::{Session, Tunnel, TunnelKind};
use comfy_table::{
    presets::{NOTHING, UTF8_FULL},
    Table,
};
use serde::Serialize;
use std::collections::HashMap;
use std::io::IsTerminal;

pub fn json(value: &impl Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|_| "Cannot serialize output")?
    );
    Ok(())
}

fn short_id(id: &str) -> String {
    if uuid::Uuid::parse_str(id).is_ok() {
        id[..8].to_owned()
    } else {
        id.to_owned()
    }
}

fn new_table() -> Table {
    let mut table = Table::new();
    table.load_preset(if std::io::stdout().is_terminal() {
        UTF8_FULL
    } else {
        NOTHING
    });
    table
}

fn format_host_port(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn format_session_target(s: &Session) -> String {
    if s.port == 22 && !s.host.contains(':') {
        format!("{}@{}", s.user, s.host)
    } else {
        format!("{}@{}", s.user, format_host_port(&s.host, s.port))
    }
}

fn tunnel_destination(tunnel: &Tunnel) -> String {
    if tunnel.kind == TunnelKind::Dynamic {
        return "SOCKS".into();
    }
    match (tunnel.destination_host.as_deref(), tunnel.destination_port) {
        (Some(host), Some(port)) => format_host_port(host, port),
        _ => "-".into(),
    }
}

pub fn sessions(sessions: &[Session], as_json: bool) -> Result<(), String> {
    if as_json {
        return json(&sessions);
    }
    if sessions.is_empty() {
        println!("No sessions.");
        return Ok(());
    }
    let mut table = new_table();
    table.set_header([
        "ID",
        "Name",
        "Group",
        "Target",
        "Tags",
        "Fav",
        "Last Attempt",
    ]);
    for s in sessions {
        table.add_row([
            short_id(&s.id),
            s.name.clone(),
            s.group.clone().unwrap_or_else(|| "-".into()),
            format_session_target(s),
            if s.tags.is_empty() {
                "-".into()
            } else {
                s.tags.join(", ")
            },
            if s.favorite {
                "*".into()
            } else {
                String::new()
            },
            s.last_connect_attempt_at
                .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
                .unwrap_or_else(|| "-".into()),
        ]);
    }
    println!("{table}");
    Ok(())
}

pub fn session(value: &Session, as_json: bool) -> Result<(), String> {
    if as_json {
        return json(value);
    }
    println!(
        "ID: {}\nName: {}\nGroup: {}\nHost: {}\nUser: {}\nPort: {}\nIdentity: {}\nJump: {}\nTags: {}\nDescription: {}\nFavorite: {}\nLast attempt: {}\nCreated: {}\nUpdated: {}",
        value.id,
        value.name,
        value.group.as_deref().unwrap_or("-"),
        value.host,
        value.user,
        value.port,
        value.identity_file.as_deref().unwrap_or("-"),
        value.jump_host.as_deref().unwrap_or("-"),
        if value.tags.is_empty() {
            "-".to_owned()
        } else {
            value.tags.join(", ")
        },
        value.description.as_deref().unwrap_or("-"),
        if value.favorite { "yes" } else { "no" },
        value
            .last_connect_attempt_at
            .map(|t| t.to_rfc3339())
            .unwrap_or_else(|| "Never".into()),
        value.created_at.to_rfc3339(),
        value.updated_at.to_rfc3339(),
    );
    Ok(())
}

pub fn tunnels(tunnels: &[Tunnel], sessions: &[Session], as_json: bool) -> Result<(), String> {
    if as_json {
        return json(&tunnels);
    }
    if tunnels.is_empty() {
        println!("No tunnels.");
        return Ok(());
    }
    let session_names: HashMap<&str, &str> = sessions
        .iter()
        .map(|s| (s.id.as_str(), s.name.as_str()))
        .collect();
    let mut table = new_table();
    table.set_header([
        "ID",
        "Name",
        "Session",
        "Kind",
        "Listen",
        "Destination",
        "Public",
    ]);
    for t in tunnels {
        let session = session_names
            .get(t.session_id.as_str())
            .copied()
            .unwrap_or(&t.session_id);
        table.add_row([
            short_id(&t.id),
            t.name.clone(),
            session.to_owned(),
            t.kind.as_str().to_owned(),
            format_host_port(&t.bind, t.listen_port),
            tunnel_destination(t),
            if t.allow_public_bind { "yes" } else { "no" }.to_owned(),
        ]);
    }
    println!("{table}");
    Ok(())
}

pub fn tunnel(value: &Tunnel, session_name: Option<&str>, as_json: bool) -> Result<(), String> {
    if as_json {
        return json(value);
    }
    let session = match session_name {
        Some(name) => format!("{name} ({})", short_id(&value.session_id)),
        None => value.session_id.clone(),
    };
    println!(
        "ID: {}\nName: {}\nSession: {}\nKind: {}\nListen: {}\nDestination: {}\nPublic bind: {}\nCreated: {}\nUpdated: {}",
        value.id,
        value.name,
        session,
        value.kind.as_str(),
        format_host_port(&value.bind, value.listen_port),
        tunnel_destination(value),
        if value.allow_public_bind { "yes" } else { "no" },
        value.created_at.to_rfc3339(),
        value.updated_at.to_rfc3339(),
    );
    Ok(())
}
pub fn command(args: &[String], as_json: bool) -> Result<(), String> {
    native_command("ssh", args, as_json)
}
pub fn native_command(program: &str, args: &[String], as_json: bool) -> Result<(), String> {
    if as_json {
        return json(&serde_json::json!({"program":program,"args":args}));
    }
    let quote = |arg: &String| {
        if arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-./:@=,".contains(c))
        {
            arg.clone()
        } else if cfg!(windows) {
            format!("'{}'", arg.replace('\'', "''"))
        } else {
            format!("'{}'", arg.replace('\'', "'\\''"))
        }
    };
    println!(
        "{program} {}",
        args.iter().map(quote).collect::<Vec<_>>().join(" ")
    );
    Ok(())
}
