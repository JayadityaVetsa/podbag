#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

#[test]
fn destination_pvc_errors_only_suggest_migrating_missing_claims() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let kubectl = dir.path().join("kubectl");
    fs::write(
        &kubectl,
        r#"#!/bin/sh
case "$1 $3 $4 $5" in
  "config --minify -o jsonpath={.contexts[0]}")
    printf '{"name":"%s","context":{"namespace":"default"}}\n' "$7"
    ;;
  "--context=src get pods app")
    printf '%s\n' '{"apiVersion":"v1","kind":"Pod","metadata":{"uid":"source","name":"app"},"spec":{"containers":[{"name":"app","image":"test"}],"volumes":[{"name":"data","persistentVolumeClaim":{"claimName":"data"}}]}}'
    ;;
  "--context=dst get pvc data")
    case "$LOOKUP" in
      missing)
        case " $* " in
          *" --ignore-not-found "*) exit 0 ;;
          *) echo 'Error from server (NotFound): persistentvolumeclaims "data" not found' >&2; exit 1 ;;
        esac ;;
      refused)
        echo 'E1217 13:37:11.488981 78135 memcache.go:381] discovery failed' >&2
        echo 'The connection to the server was refused' >&2
        exit 1 ;;
      forbidden)
        echo 'Error from server (Forbidden): cannot get persistentvolumeclaims' >&2
        exit 1 ;;
    esac ;;
  *) echo "unexpected kubectl call: $*" >&2; exit 2 ;;
esac
"#,
    )?;
    fs::set_permissions(kubectl, fs::Permissions::from_mode(0o755))?;

    for (lookup, expected) in [
        ("missing", "Migrate destination PVC data first"),
        ("refused", "The connection to the server was refused"),
        ("forbidden", "Error from server (Forbidden)"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_podbag"))
            .args([
                "kube",
                "migrate",
                "pod",
                "app",
                "--from",
                "src",
                "--to",
                "dst",
                "--from-namespace",
                "default",
                "--to-namespace",
                "default",
            ])
            .env("PATH", dir.path())
            .env("LOOKUP", lookup)
            .output()?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{lookup}: {stderr}");
        assert!(stderr.contains(expected), "{lookup}: {stderr}");
        assert_eq!(
            stderr.contains("Migrate destination PVC"),
            lookup == "missing",
            "{stderr}"
        );
        assert!(!stderr.contains("memcache.go"), "{stderr}");
    }
    Ok(())
}
