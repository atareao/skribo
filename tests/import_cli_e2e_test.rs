//! E2E del binario `skribo import wordpress`.
//!
//! RED (T1.1): el reporte debe hablar de episodios/páginas (Modelo B), no de
//! "Posts importados". Contra los stubs `todo!()` actuales la importación
//! real aborta (panic), así que el test de reporte falla: estado RED esperado.

use std::process::Command;

fn fixture_wxr() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal.wxr")
}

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

#[test]
fn cli_reporte_habla_de_episodios_y_paginas() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("e2e.db");
    let media = dir.path().join("media");

    let output = Command::new(env!("CARGO_BIN_EXE_skribo"))
        .args([
            "import",
            "wordpress",
            "--input",
            fixture_wxr().to_str().expect("ruta utf8"),
            "--dry-run",
        ])
        .env("SKRIBO_DB_PATH", &db)
        .env("SKRIBO_MEDIA_DIR", &media)
        .output()
        .expect("ejecutar binario");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "import debe completar; stdout={stdout} stderr={stderr}"
    );
    assert!(
        stdout.contains("Episodios/Páginas importados:"),
        "el reporte debe usar la nomenclatura Modelo B; fue: {stdout}"
    );
    assert!(
        !stdout.contains("Posts importados:"),
        "el reporte ya no debe hablar de posts; fue: {stdout}"
    );
}
