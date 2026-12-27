//! Das Fehlerheft: Aufgaben, die schon einmal nicht gestimmt haben und noch nicht wieder sitzen. Es entsteht aus den gespeicherten Ergebnissen, sehen kann es nur die Person selbst.
use crate::auth::Nutzer;
use crate::db::heute;
use crate::{Fehler, Mitte, R, api, arbeit, runde};
use axum::Json;
use axum::extract::State;
use chrono::Datelike;
use gemeinsam::*;
use std::collections::BTreeMap;

/// Mehr zeigt das Heft nicht, die neuesten Fehler gehen vor.
const HOECHSTENS: usize = 200;

fn tag(am: i64) -> i64 { chrono::DateTime::from_timestamp(am, 0).map_or(0, |t| i64::from(t.with_timezone(&chrono_tz::Europe::Berlin).date_naive().num_days_from_ce())) }

/// Eine Aufgabe aus einer Arbeit. Überschrift, Material und Bild stehen bei der ersten Teilaufgabe und kommen hier mit.
pub fn teilaufgabe(alle: &[Aufgabe], i: usize) -> Option<Aufgabe> {
    let mut a = alle.get(i)?.clone();
    if let Some(erste) = gruppen(alle).into_iter().find(|g| g.contains(&i)).and_then(|g| alle.get(g.start)).filter(|_| a.teil) {
        if a.titel.is_empty() { a.titel = erste.titel.clone(); }
        if a.material.is_empty() { a.material = erste.material.clone(); }
        if a.grafik.is_none() { a.grafik = erste.grafik.clone(); }
    }
    a.teil = false;
    Some(a)
}

/// Unter welchem Namen eine Aufgabe im Heft steht: `f…`, `v…` und `m…` wie im Quiz, `a{Arbeit}-{Stelle}` aus einer Probearbeit. Zuordnen und Lücken aus dem Lernpfad gehören zu keiner festen Aufgabe.
fn name(frage: String, probearbeit: Option<i64>) -> Option<String> {
    match probearbeit { Some(p) => Some(format!("a{p}-{}", frage.strip_prefix('p')?)), None => Some(frage).filter(|f| f.starts_with(['f', 'v', 'a', 'm'])) }
}

fn heft(m: &Mitte, n: &Nutzer) -> R<Vec<HeftEintrag>> {
    let mut staende = BTreeMap::<String, (HeftStand, i64)>::new();
    let zeilen = m.db.alle("SELECT l.frage, l.kapitel, l.art, l.anteil, l.am, b.probearbeit, l.quelle = 'probe' FROM leistungen l LEFT JOIN bearbeitungen b ON l.quelle = 'probe' AND b.id = l.herkunft WHERE l.nutzer = ? ORDER BY l.id", [n.0.id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, f64>(3)?, r.get::<_, i64>(4)?, r.get::<_, Option<i64>>(5)?, r.get::<_, bool>(6)?)))?;
    for (frage, kapitel, art, anteil, am, probearbeit, aus_probe) in zeilen {
        if aus_probe && probearbeit.is_none() { continue; }
        let Some(name) = name(frage, probearbeit) else { continue };
        // Eine freie Antwort muss nicht vollkommen sein.
        let stimmt = anteil >= if art == "frei" { 0.75 } else { 0.999 };
        let s = staende.entry(name).or_insert((HeftStand::default(), kapitel));
        *s = (s.0.nach(stimmt, am, tag(am)), kapitel);
    }
    let mut offen: Vec<_> = staende.into_iter().filter(|(_, (s, _))| s.offen).collect();
    offen.sort_by_key(|(_, (s, _))| std::cmp::Reverse(s.am));
    offen.truncate(HOECHSTENS);

    let sichtbar: BTreeMap<i64, ZettelKurz> = api::sichtbare(m, n)?.into_iter().filter(|z| z.quiz).map(|z| (z.id, z)).collect();
    let (mut arbeiten, heute) = (BTreeMap::<i64, Option<Vec<Aufgabe>>>::new(), i64::from(heute().num_days_from_ce()));
    let mut aus = vec![];
    for (schluessel, (s, kapitel)) in offen {
        let Some((ganz, thema)) = m.db.eins("SELECT ganz, thema FROM zettel WHERE id = ?", [kapitel], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? else { continue };
        let Some(z) = sichtbar.get(&ganz) else { continue };
        let aufgabe = match schluessel.strip_prefix('a').and_then(|r| r.split_once('-')).and_then(|(p, i)| Some((p.parse::<i64>().ok()?, i.parse::<usize>().ok()?))) {
            Some((p, i)) => {
                if let std::collections::btree_map::Entry::Vacant(neu) = arbeiten.entry(p) {
                    // Gibt es die abgegebene Arbeit noch, und darf die Person sie noch sehen?
                    let b = m.db.eins("SELECT id FROM bearbeitungen WHERE nutzer = ? AND probearbeit = ? AND abgegeben ORDER BY id DESC LIMIT 1", [n.0.id, p], |r| r.get::<_, i64>(0))?;
                    neu.insert(b.and_then(|b| arbeit::bearbeitung(m, n, b).ok()).map(|b| b.aufgaben));
                }
                arbeiten[&p].as_ref().and_then(|a| teilaufgabe(a, i))
            }
            None => runde::aufgabe_zu(m, &schluessel)?.map(|f| f.aufgabe),
        };
        let Some(mut aufgabe) = aufgabe.filter(Aufgabe::brauchbar) else { continue };
        (aufgabe.kapitel, aufgabe.thema) = (kapitel, thema.clone());
        aus.push(HeftEintrag { schluessel, zettel: ganz, titel: z.titel.clone(), fach: z.fach.clone(), thema, aufgabe, am: s.am, mal: s.mal, gut: s.gut, heute: s.zuletzt == heute });
    }
    Ok(aus)
}

/// Offene Fehler je Fach.
pub fn je_fach(m: &Mitte, n: &Nutzer) -> R<BTreeMap<String, u32>> {
    let mut aus = BTreeMap::new();
    for e in heft(m, n)? { *aus.entry(e.fach).or_default() += 1; }
    Ok(aus)
}

/// Heute noch zu üben und insgesamt offen.
pub fn zahlen(m: &Mitte, n: &Nutzer) -> R<(u32, u32)> { let h = heft(m, n)?; Ok((h.iter().filter(|e| !e.heute).count() as u32, h.len() as u32)) }

pub async fn liste(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<HeftEintrag>>> { Ok(Json(heft(&m, &n)?)) }

/// Ein Quiz aus den Fehlern, zuerst was heute noch nicht dran war und am längsten wartet. `zettel`: nur aus diesem.
pub async fn ueben(State(m): State<Mitte>, n: Nutzer, Json(zettel): Json<Option<i64>>) -> R<Json<Runde>> {
    let mut h: Vec<HeftEintrag> = heft(&m, &n)?.into_iter().filter(|e| zettel.is_none_or(|z| z == e.zettel)).collect();
    if h.is_empty() { return Err(Fehler::eingabe("Hier ist gerade nichts zu üben.")); }
    h.sort_by_key(|e| (e.heute, e.am));
    h.truncate(FEHLER_JE_RUNDE);
    let mut w = Wuerfel(rand::random());
    w.mische(&mut h);
    let mut fragen = vec![];
    for e in h {
        let mut f = runde::aufgabe_zu(&m, &e.schluessel)?.unwrap_or_else(|| RundenFrage { schluessel: e.schluessel.clone(), ..Default::default() });
        (f.aufgabe, f.zettel) = (e.aufgabe, e.zettel);
        f.aufgabe.mische(&mut w);
        fragen.push(f);
    }
    runde::aus_fragen(&m, &n, "Fehlerheft", fragen)
}
