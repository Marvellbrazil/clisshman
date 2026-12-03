use super::confirm;
use crate::{
    cli::{ListArgs, TunnelCommands},
    model::Tunnel,
    output,
    service::AppService,
};

fn print_tunnel(tunnel: &Tunnel, service: &AppService, json: bool) -> Result<(), String> {
    let session_name = if json {
        None
    } else {
        service.get(&tunnel.session_id, None).ok().map(|s| s.name)
    };
    output::tunnel(tunnel, session_name.as_deref(), json)
}

pub(super) fn tunnels(
    command: TunnelCommands,
    service: &AppService,
    json: bool,
) -> Result<i32, String> {
    match command {
        TunnelCommands::Add(args) => print_tunnel(&service.add_tunnel(args)?, service, json)?,
        TunnelCommands::List(args) => {
            let tunnels = service.list_tunnels(&args)?;
            let sessions = if json {
                Vec::new()
            } else {
                service.list(&ListArgs::default())?
            };
            output::tunnels(&tunnels, &sessions, json)?;
        }
        TunnelCommands::Show(args) => {
            print_tunnel(&service.get_tunnel(&args.target)?, service, json)?
        }
        TunnelCommands::Edit(args) => print_tunnel(&service.edit_tunnel(args)?, service, json)?,
        TunnelCommands::Delete(args) => {
            if confirm("Delete tunnel?", args.yes, json)? {
                print_tunnel(&service.delete_tunnel(&args.target)?, service, json)?;
            }
        }
        TunnelCommands::Run(args) => {
            let tunnel = service.get_tunnel(&args.target)?;
            let extra = crate::service::tunnel_args(&tunnel)?;
            let session = service.get(&tunnel.session_id, None)?;
            if args.dry_run {
                output::command(
                    &crate::connect::SshConnection::build_args(&session, &extra),
                    json,
                )?;
            } else {
                if json {
                    return Err("Use --dry-run with --json for tunnel run".into());
                }
                eprintln!(
                    "Tunnel '{}' binds {}:{} ({:?}); Ctrl+C stops it.",
                    tunnel.name, tunnel.bind, tunnel.listen_port, tunnel.kind
                );
                let session = service.record_attempt(&session.id)?;
                return crate::connect::SshConnection::execute(&session, &extra);
            }
        }
    }
    Ok(0)
}
