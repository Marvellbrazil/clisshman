use clisshman::{
    cli::*,
    model::TunnelKind,
    service::{tunnel_args, AppService},
    storage::StorageManager,
};
#[test]
fn tunnel_crud_args_and_session_references() {
    let dir = tempfile::tempdir().unwrap();
    let service = AppService::new(StorageManager::with_dir(dir.path().into()).unwrap());
    let session = service
        .add(AddArgs {
            host: Some("localhost".into()),
            username: Some("deploy".into()),
            ..Default::default()
        })
        .unwrap();
    let tunnel = service
        .add_tunnel(TunnelAddArgs {
            name: "database".into(),
            session: session.id.clone(),
            group: None,
            kind: TunnelKind::Local,
            bind: "127.0.0.1".into(),
            listen_port: 15432,
            destination_host: Some("db.internal".into()),
            destination_port: Some(5432),
            allow_public_bind: false,
        })
        .unwrap();
    assert_eq!(
        tunnel_args(&tunnel).unwrap(),
        [
            "-N",
            "-o",
            "ExitOnForwardFailure=yes",
            "-L",
            "127.0.0.1:15432:db.internal:5432"
        ]
    );
    assert!(service.delete(&session.id, None).is_err());
    let mut remote = tunnel.clone();
    remote.kind = TunnelKind::Remote;
    remote.destination_host = Some("::1".into());
    assert_eq!(
        tunnel_args(&remote).unwrap().last().unwrap(),
        "127.0.0.1:15432:[::1]:5432"
    );
    assert_eq!(tunnel_args(&remote).unwrap()[3], "-R");
    remote.destination_port = Some(0);
    assert!(tunnel_args(&remote).is_err());
    let mut dynamic_invalid = tunnel.clone();
    dynamic_invalid.kind = TunnelKind::Dynamic;
    assert!(tunnel_args(&dynamic_invalid).is_err());
    let dynamic = service
        .edit_tunnel(TunnelEditArgs {
            target: tunnel.id.clone(),
            kind: Some(TunnelKind::Dynamic),
            bind: Some("::1".into()),
            ..Default::default()
        })
        .unwrap();
    assert!(dynamic.destination_host.is_none());
    assert_eq!(
        tunnel_args(&dynamic).unwrap().last().unwrap(),
        "[::1]:15432"
    );
    assert!(service
        .edit_tunnel(TunnelEditArgs {
            target: tunnel.id.clone(),
            bind: Some("0.0.0.0".into()),
            ..Default::default()
        })
        .is_err());
    service
        .edit_tunnel(TunnelEditArgs {
            target: tunnel.id.clone(),
            bind: Some("0.0.0.0".into()),
            allow_public_bind: true,
            ..Default::default()
        })
        .unwrap();
    service.delete_tunnel(&tunnel.id).unwrap();
    service.delete(&session.id, None).unwrap();
}

#[test]
fn tunnel_list_filters_by_session_group_kind_and_name() {
    let dir = tempfile::tempdir().unwrap();
    let service = AppService::new(StorageManager::with_dir(dir.path().into()).unwrap());
    let prod = service
        .add(AddArgs {
            name: Some("web-prod".into()),
            group: Some("production".into()),
            host: Some("prod.internal".into()),
            username: Some("deploy".into()),
            ..Default::default()
        })
        .unwrap();
    let staging = service
        .add(AddArgs {
            name: Some("web-staging".into()),
            group: Some("staging".into()),
            host: Some("staging.internal".into()),
            username: Some("deploy".into()),
            ..Default::default()
        })
        .unwrap();
    service
        .add_tunnel(TunnelAddArgs {
            name: "db-prod".into(),
            session: prod.id.clone(),
            group: None,
            kind: TunnelKind::Local,
            bind: "127.0.0.1".into(),
            listen_port: 15432,
            destination_host: Some("db.internal".into()),
            destination_port: Some(5432),
            allow_public_bind: false,
        })
        .unwrap();
    service
        .add_tunnel(TunnelAddArgs {
            name: "socks-staging".into(),
            session: staging.id,
            group: None,
            kind: TunnelKind::Dynamic,
            bind: "127.0.0.1".into(),
            listen_port: 1080,
            destination_host: None,
            destination_port: None,
            allow_public_bind: false,
        })
        .unwrap();

    assert_eq!(
        service
            .list_tunnels(&TunnelListArgs::default())
            .unwrap()
            .len(),
        2
    );
    let by_session = service
        .list_tunnels(&TunnelListArgs {
            session: Some("web-prod".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_session.len(), 1);
    assert_eq!(by_session[0].name, "db-prod");

    let by_group = service
        .list_tunnels(&TunnelListArgs {
            group: Some("STAGING".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_group.len(), 1);
    assert_eq!(by_group[0].name, "socks-staging");

    let by_kind = service
        .list_tunnels(&TunnelListArgs {
            kind: Some(TunnelKind::Dynamic),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_kind.len(), 1);
    assert_eq!(by_kind[0].name, "socks-staging");

    let by_name = service
        .list_tunnels(&TunnelListArgs {
            name: Some("PROD".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_name.len(), 1);
    assert_eq!(by_name[0].name, "db-prod");
}
