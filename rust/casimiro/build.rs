//! Incrusta el manifiesto de Windows: controles modernos (los que exponen bien
//! su información a NVDA y JAWS) y nitidez con cualquier escala de pantalla.

use embed_manifest::manifest::{DpiAwareness, Setting};
use embed_manifest::{embed_manifest, new_manifest};

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let manifiesto = new_manifest("Casimiro")
            .dpi_awareness(DpiAwareness::PerMonitorV2)
            .long_path_aware(Setting::Enabled);
        embed_manifest(manifiesto).expect("no se pudo incrustar el manifiesto de Windows");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
