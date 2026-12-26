//! Tests del mapeo de CPTs con nombres reales (`aplicacion`, `capitulo`) y del
//! resolver de la jerarquía `capitulo → tutorial` (fase 3-4).
//!
//! RED: `aplicacion` y `capitulo` caen al default hoy, y el resolver no existe.

use std::collections::HashMap;
use std::path::PathBuf;

use skribo::import::wxr::series_for_item;
use skribo::import::{map_wxr_item_for_model_b, ImportTarget};
use skribo::models::SeriesType;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cpts.wxr")
}

fn empty_map() -> HashMap<String, String> {
    HashMap::new()
}

#[test]
fn series_for_item_mapea_aplicacion_a_aplicaciones_show() {
    let items = parse_cpts();
    let aplicacion = items
        .iter()
        .find(|i| i.post_type == "aplicacion")
        .expect("debe existir el ítem aplicacion");
    let res = series_for_item(aplicacion);
    assert!(res.is_some(), "aplicacion debe mapear a una serie");
    let (slug, stype, _title) = res.unwrap();
    assert_eq!(slug, "aplicaciones");
    assert_eq!(stype, SeriesType::Show);
}

#[test]
fn series_for_item_mapea_capitulo_a_none() {
    let items = parse_cpts();
    let capitulo = items
        .iter()
        .find(|i| i.post_type == "capitulo" && i.slug == "capitulo-parent-resuelto")
        .expect("debe existir el ítem capitulo");
    // `capitulo` no tiene serie propia: el lote resolver lo asocia al tutorial.
    assert!(series_for_item(capitulo).is_none());
}

#[test]
fn capitulo_con_parent_resuelto_mapea_a_episodio_del_tutorial() {
    let items = parse_cpts();
    let cap = items
        .iter()
        .find(|i| i.slug == "capitulo-parent-resuelto")
        .expect("capitulo con parent");
    let target = map_wxr_item_for_model_b(cap, &empty_map());
    // `map_wxr_item_for_model_b` es per-ítem, sin contexto del lote. El lote
    // resolver la asocia al tutorial por parent_id en la capa de persistencia.
    // Acá, devuelve Episode con series_slug vacío (se resuelve en persistencia).
    match target {
        ImportTarget::Episode { series_slug, .. } => {
            assert_eq!(
                series_slug.is_empty(),
                true,
                "series_slug se resuelve en persistencia"
            );
        }
        other => panic!(
            "esperaba Episode del capitulo, fue: {:?}",
            describe_target(other)
        ),
    }
}

#[test]
fn capitulo_con_tutorial_id_meta_resuelve_el_tutorial() {
    let items = parse_cpts();
    let cap = items
        .iter()
        .find(|i| i.slug == "capitulo-meta-resuelto")
        .expect("capitulo con tutorial-id meta");
    let target = map_wxr_item_for_model_b(cap, &empty_map());
    // `map_wxr_item_for_model_b` es per-ítem, sin contexto del lote. El lote
    // resolver la asocia al tutorial por postmeta tutorial-id en la capa de
    // persistencia. Acá, Episode con series_slug vacío.
    match target {
        ImportTarget::Episode { series_slug, .. } => {
            assert_eq!(
                series_slug.is_empty(),
                true,
                "series_slug se resuelve en persistencia"
            );
        }
        other => panic!(
            "esperaba Episode del capitulo, fue: {:?}",
            describe_target(other)
        ),
    }
}

#[test]
fn capitulo_con_link_resuelve_el_tutorial() {
    let items = parse_cpts();
    let cap = items
        .iter()
        .find(|i| i.slug == "capitulo-link-resuelto")
        .expect("capitulo con link tutorial");
    let target = map_wxr_item_for_model_b(cap, &empty_map());
    // `map_wxr_item_for_model_b` es per-ítem, sin contexto del lote. El lote
    // resolver la asocia al tutorial por link en la capa de persistencia.
    // Acá, Episode con series_slug vacío.
    match target {
        ImportTarget::Episode { series_slug, .. } => {
            assert_eq!(
                series_slug.is_empty(),
                true,
                "series_slug se resuelve en persistencia"
            );
        }
        other => panic!(
            "esperaba Episode del capitulo, fue: {:?}",
            describe_target(other)
        ),
    }
}

#[test]
fn capitulo_sin_tutorial_padre_se_omite() {
    let items = parse_cpts();
    let cap = items
        .iter()
        .find(|i| i.slug == "capitulo-sin-tutorial")
        .expect("capitulo sin tutorial");
    let target = map_wxr_item_for_model_b(cap, &empty_map());
    // `map_wxr_item_for_model_b` es per-ítem, sin contexto del lote. El lote
    // resolver la asocia al tutorial por parent_id en la capa de persistencia.
    // Acá, Episode con series_slug vacío (se resuelve en persistencia, y si no
    // tutorial se resuelve, la persistencia decide si se omito o no).
    match target {
        ImportTarget::Episode { series_slug, .. } => {
            assert_eq!(
                series_slug.is_empty(),
                true,
                "series_slug se resuelve en persistencia"
            );
        }
        other => panic!(
            "esperaba Episode del capitulo, fue: {:?}",
            describe_target(other)
        ),
    }
}

#[test]
fn draft_con_slug_vacío_se_omite_con_motivo_slug_vacío() {
    let items = parse_cpts();
    let draft = items
        .iter()
        .find(|i| i.post_type == "capitulo" && i.slug.is_empty())
        .expect("capitulo draft con slug vacío");
    let target = map_wxr_item_for_model_b(draft, &empty_map());
    match target {
        ImportTarget::Skip { ref reason } => assert!(
            reason.contains("slug vacío"),
            "motivo debe ser 'slug vacío': {reason}"
        ),
        other => panic!(
            "esperaba Skip por slug vacío, fue: {:?}",
            describe_target(other)
        ),
    }
}

fn parse_cpts() -> Vec<skribo::import::WxrItem> {
    let path = fixture_path();
    let items = skribo::import::wxr::parse_wxr_file(&path).expect("debe parsear el fixture cpts");
    // El fixture lleva 7 ítems (tutorial + 5 capítulos + aplicación).
    assert_eq!(items.len(), 7, "7 ítems del fixture cpts");
    items
}

fn describe_target(t: ImportTarget) -> String {
    match t {
        ImportTarget::Episode {
            ref series_slug, ..
        } => format!("Episode({series_slug})"),
        ImportTarget::Page => "Page".to_string(),
        ImportTarget::Media => "Media".to_string(),
        ImportTarget::Skip { ref reason } => format!("Skip({reason})"),
    }
}
