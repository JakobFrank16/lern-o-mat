//! Versionierte Umbau-Schritte der Datenbank. Jede Fassung liegt als eigene Datei in
//! `../migrationen/`; die Nummer steht in `PRAGMA user_version`. Neue Schritte kommen als
//! neue Datei dazu, beim Öffnen wird der Reihe nach umgebaut. Fassung 2 ordnet zusätzlich
//! Daten in Rust um (`db::auf_fassung_2`).

/// Neueste Fassung; ältere Datenbanken werden beim Öffnen bis hierher umgebaut.
pub const FASSUNG: i64 = 20;

/// SQL der Fassung 2, die `db::auf_fassung_2` um die Daten herum anwendet.
pub const ZWEI: &str = include_str!("../migrationen/fassung_02.sql");

/// (Fassung, SQL) in der Reihenfolge, in der sie angewendet werden.
pub const SCHRITTE: &[(i64, &str)] = &[
    (3, include_str!("../migrationen/fassung_03.sql")),
    (4, include_str!("../migrationen/fassung_04.sql")),
    (5, include_str!("../migrationen/fassung_05.sql")),
    (6, include_str!("../migrationen/fassung_06.sql")),
    (7, include_str!("../migrationen/fassung_07.sql")),
    (8, include_str!("../migrationen/fassung_08.sql")),
    (9, include_str!("../migrationen/fassung_09.sql")),
    (10, include_str!("../migrationen/fassung_10.sql")),
    (11, include_str!("../migrationen/fassung_11.sql")),
    (12, include_str!("../migrationen/fassung_12.sql")),
    (13, include_str!("../migrationen/fassung_13.sql")),
    (14, include_str!("../migrationen/fassung_14.sql")),
    (15, include_str!("../migrationen/fassung_15.sql")),
    (16, include_str!("../migrationen/fassung_16.sql")),
    (17, include_str!("../migrationen/fassung_17.sql")),
    (18, include_str!("../migrationen/fassung_18.sql")),
    (19, include_str!("../migrationen/fassung_19.sql")),
    (20, include_str!("../migrationen/fassung_20.sql")),
];
