//! Fotos im Browser verkleinern und als JPEG ausgeben, PDFs Seite für Seite.
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, CanvasRenderingContext2d, File, HtmlCanvasElement, ImageBitmap};

/// Längste Seite bei Heftseiten.
pub const HEFT: f64 = 2000.0;

pub async fn verkleinere(f: &File, kante: f64) -> Result<Blob, String> { zeichne(f, &f.name(), [0.0, 0.0, 1.0, 1.0], kante).await }

/// `teil`: links, oben, Breite und Höhe als Anteil. Der Rest des Bilds bleibt auf dem Gerät.
pub async fn ausschnitt(f: &Blob, teil: [f64; 4], kante: f64) -> Result<Blob, String> { zeichne(f, "Das Bild", teil, kante).await }

async fn zeichne(f: &Blob, name: &str, teil: [f64; 4], kante: f64) -> Result<Blob, String> {
    let nicht_lesbar = |_: JsValue| format!("„{name}“ kann dieser Browser nicht öffnen. Nimm JPG oder PNG.");
    let w = web_sys::window().ok_or("Kein Fenster")?;
    // Der Browser dreht das Bild dabei nach den Aufnahmedaten richtig herum.
    let b: ImageBitmap = JsFuture::from(w.create_image_bitmap_with_blob(f).map_err(nicht_lesbar)?).await.map_err(nicht_lesbar)?.unchecked_into();
    let (ganz_b, ganz_h) = (f64::from(b.width()), f64::from(b.height()));
    let (breite, hoehe) = ((ganz_b * teil[2]).max(1.0), (ganz_h * teil[3]).max(1.0));
    let m = (kante / breite.max(hoehe)).min(1.0);
    let c: HtmlCanvasElement = w.document().ok_or("Kein Dokument")?.create_element("canvas").map_err(nicht_lesbar)?.unchecked_into();
    c.set_width((breite * m).max(1.0) as u32);
    c.set_height((hoehe * m).max(1.0) as u32);
    let k: CanvasRenderingContext2d = c.get_context("2d").ok().flatten().ok_or("Zu wenig Speicher für das Foto.")?.unchecked_into();
    // Durchsichtiges wäre in JPEG sonst schwarz.
    k.set_fill_style_str("#fff");
    k.fill_rect(0.0, 0.0, breite * m, hoehe * m);
    k.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(&b, ganz_b * teil[0], ganz_h * teil[1], breite, hoehe, 0.0, 0.0, breite * m, hoehe * m).map_err(nicht_lesbar)?;
    b.close();
    let p = js_sys::Promise::new(&mut |ja, _| {
        let zurueck = Closure::once_into_js(move |x: JsValue| { let _ = ja.call1(&JsValue::NULL, &x); });
        let _ = c.to_blob_with_type_and_encoder_options(zurueck.unchecked_ref(), "image/jpeg", &0.85.into());
    });
    let aus = JsFuture::from(p).await.map_err(nicht_lesbar)?;
    // Speicher sofort freigeben: Safari begrenzt ihn für Zeichenflächen.
    c.set_width(0);
    aus.dyn_into::<Blob>().map_err(|_| "Zu wenig Speicher für das Foto.".into())
}

/// Aus einem Foto wird ein Bild, aus einem PDF eins je Seite. Umgewandelt wird auf dem Gerät (oeffentlich/pdf-leser.js).
pub async fn seiten(f: &File, hoechstens: u32) -> Result<Vec<Blob>, String> {
    if f.type_() != "application/pdf" && !f.name().to_lowercase().ends_with(".pdf") { return Ok(vec![verkleinere(f, HEFT).await?]); }
    let schlecht = |e: JsValue| { leptos::logging::warn!("PDF: {e:?}"); format!("„{}“ lässt sich nicht öffnen. Speichere die Seiten als Bilder und lade sie so hoch.", f.name()) };
    let w = web_sys::window().ok_or("Kein Fenster")?;
    let tu: js_sys::Function = js_sys::Reflect::get(&w, &"lomPdfSeiten".into()).ok().and_then(|x| x.dyn_into().ok()).ok_or("Lade die Seite neu und versuche es noch einmal.")?;
    let p: js_sys::Promise = tu.call3(&JsValue::NULL, f, &HEFT.into(), &hoechstens.into()).map_err(schlecht)?.unchecked_into();
    let bilder: js_sys::Array = JsFuture::from(p).await.map_err(schlecht)?.unchecked_into();
    Ok(bilder.iter().filter_map(|b| b.dyn_into::<Blob>().ok()).collect())
}

pub fn dateien(ev: &web_sys::Event) -> Vec<File> {
    let Some(i) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return vec![] };
    let l = i.files();
    let v = (0..l.as_ref().map_or(0, |l| l.length())).filter_map(|n| l.as_ref()?.get(n)).collect();
    i.set_value("");
    v
}
