//! Lomi, der kleine Lern-Roboter, der durch den Lernpfad führt. Selbst gezeichnet; bewegt wird er nur mit CSS.
use leptos::prelude::*;

/// Haltungen: „ruht“, „winkt“, „denkt“, „jubelt“, „zeigt“.
#[component]
pub fn Figur(#[prop(into)] pose: Signal<&'static str>) -> impl IntoView {
    view! { <svg class=move || format!("lomi {}", pose.get()) viewBox="0 0 160 176" aria-hidden="true">
        <ellipse class="lomi-schatten" cx="80" cy="169" rx="38" ry="5"/>
        <g class="lomi-koerper">
            <path class="lomi-arm links" d="M42 118c-14 2-20 12-19 24"/>
            <path class="lomi-arm rechts" d="M118 118c14 2 20 12 19 24"/>
            <path class="lomi-bein" d="M66 146v14M94 146v14"/>
            <rect class="lomi-huelle" x="44" y="98" width="72" height="52" rx="24"/>
            <path class="lomi-buch" d="M80 118c-5-4-12-5-18-4v18c6-1 13 0 18 4 5-4 12-5 18-4v-18c-6-1-13 0-18 4zM80 118v18"/>
            <g class="lomi-kopf">
                <path class="lomi-stab" d="M80 30V16"/>
                <circle class="lomi-licht" cx="80" cy="12" r="8"/>
                <rect class="lomi-ohr" x="16" y="54" width="14" height="28" rx="7"/>
                <rect class="lomi-ohr" x="130" y="54" width="14" height="28" rx="7"/>
                <rect class="lomi-huelle" x="24" y="28" width="112" height="78" rx="34"/>
                <rect class="lomi-schirm" x="35" y="39" width="90" height="56" rx="24"/>
                <g class="lomi-augen"><rect x="53" y="54" width="13" height="22" rx="6.5"/><rect x="94" y="54" width="13" height="22" rx="6.5"/></g>
                <path class="lomi-froh" d="M50 70c3-9 16-9 19 0M91 70c3-9 16-9 19 0"/>
                <path class="lomi-mund" d="M72 81c4 5 12 5 16 0"/>
            </g>
        </g>
    </svg> }
}

/// Figur mit Sprechblase. Ein neuer Text erscheint mit einer kleinen Bewegung und wird vorgelesen, wenn jemand eine Vorlesehilfe nutzt.
#[component]
pub fn Spricht(#[prop(into)] pose: Signal<&'static str>, children: Children) -> impl IntoView {
    view! { <div class="spricht"><Figur pose/><div class="sprechblase">{children()}</div></div> }
}
