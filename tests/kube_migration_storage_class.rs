#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

#[test]
fn claim_migration_checks_storage_class_and_binding() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let kubectl = dir.path().join("kubectl");
    fs::write(
        &kubectl,
        r#"#!/bin/sh
case "$1 $3 $4 $5" in
  "config --minify -o jsonpath={.contexts[0]}")
    printf '{"name":"%s","context":{"namespace":"default"}}\n' "$7"
    ;;
  "--context=src get persistentvolumeclaims data")
    printf '%s\n' '{"apiVersion":"v1","kind":"PersistentVolumeClaim","metadata":{"uid":"source","name":"data"},"spec":{"storageClassName":"source-class","accessModes":["ReadWriteOnce"],"resources":{"requests":{"storage":"1Gi"}}},"status":{"phase":"Pending"}}'
    ;;
  "--context=dst get storageclass source-class")
    if [ "$PHASE" != MissingClass ]; then
      printf '%s\n' 'storageclass.storage.k8s.io/source-class'
    fi
    ;;
  "--context=dst create -f -")
    cat >/dev/null
    printf '%s\n' '{"metadata":{"uid":"destination"}}'
    ;;
  "--context=dst get persistentvolumeclaims data")
    printf '{"metadata":{"uid":"destination"},"status":{"phase":"%s"}}\n' "$PHASE"
    ;;
  *) echo "unexpected kubectl call: $*" >&2; exit 2 ;;
esac
"#,
    )?;
    fs::set_permissions(kubectl, fs::Permissions::from_mode(0o755))?;
    let path = std::env::join_paths([dir.path(), "/usr/bin".as_ref(), "/bin".as_ref()])
        .map_err(std::io::Error::other)?;

    for phase in ["MissingClass", "Pending", "Bound"] {
        let output = Command::new(env!("CARGO_BIN_EXE_podbag"))
            .args([
                "kube",
                "migrate",
                "claim",
                "data",
                "--from",
                "src",
                "--to",
                "dst",
                "--from-namespace",
                "default",
                "--to-namespace",
                "default",
            ])
            .env("PATH", &path)
            .env("PHASE", phase)
            .output()?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        match phase {
            "MissingClass" => {
                assert!(!output.status.success(), "{stdout}");
                assert!(
                    stderr.contains("StorageClass source-class does not exist"),
                    "{stderr}"
                );
                assert!(!stderr.lines().any(|line| line == "create"), "{stderr}");
            }
            "Pending" => {
                assert!(!output.status.success(), "{stdout}");
                assert!(stderr.contains("phase: Pending"), "{stderr}");
                assert!(!stdout.contains("verified"), "{stdout}");
            }
            _ => {
                assert!(output.status.success(), "{stderr}");
                let result: serde_json::Value = serde_json::from_slice(&output.stdout)?;
                assert_eq!(result["verified"], true, "{stdout}");
            }
        }
    }
    Ok(())
}
