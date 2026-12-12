//! E2E del binario: entrada inexistente → exit != 0 + mensaje de error.

use std::process::Command;

#[test]
fn cli_entrada_inexistente_falla_con_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("no-existe.wxr");
    let db = dir.path().join("e2e.db");
    let media = dir.path().join("media");

    let output = Command::new(env!("CARGO_BIN_EXE_skribo"))
        .args([
            "import",
            "wordpress",
            "--input",
            missing.to_str().expect("ruta utf8"),
            "--dry-run",
        ])
        .env("SKRIBO_DB_PATH", &db)
        .env("SKRIBO_MEDIA_DIR", &media)
        .output()
        .expect("ejecutar binario");

    assert!(
        !output.status.success(),
        "exit != 0 esperado, stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        combined.contains("no-existe.wxr")
            || combined.contains("la entrada no existe")
            || combined.contains("failed"),
        "mensaje de error esperado en salida, fue: {combined}"
    );
}
