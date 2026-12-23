.PHONY: hilfe dev frontend binary-local starten test pruefen woerterbuch ki-start ki-stop ki-status sauber

export PATH := $(HOME)/.local/bin:$(HOME)/.cargo/bin:$(PATH)
KI := $(HOME)/.local/state/lern-o-mat/ki

# Lokale KI (ki/lokal.sh); die Tokens stehen in Dateien außerhalb des Repos.
export KI_URL ?= http://localhost:18484
export KI_TOKEN_DATEI ?= $(KI)/app-token
export KI_GERAETE_TOKEN_DATEI ?= $(KI)/geraete-token
export DATEN_DIR ?= daten
export WOERTERBUCH_DIR ?= woerterbuch

hilfe:
	@echo "Lern-O-Mat"
	@echo "  make starten       bauen und starten: http://localhost:3005"
	@echo "  make ki-start      lokale KI starten (ki-stop, ki-status)"
	@echo "  make dev           Entwicklung: Backend 3005, Frontend mit Neuladen 5175"
	@echo "  make test          alle Tests"
	@echo "  make pruefen       clippy für alles"
	@echo "  make binary-local  dist/lern-o-mat, ein Programm mit Frontend"
	@echo "  make woerterbuch   Wörterbücher für die Textprüfung laden"

frontend:
	cd frontend && trunk build

binary-local: frontend
	cargo build --release -p lern-o-mat
	mkdir -p dist && cp target/release/lern-o-mat dist/

starten: binary-local woerterbuch
	./dist/lern-o-mat

dev: woerterbuch
	@mkdir -p frontend/dist
	@trap 'kill 0' INT TERM; cargo run -p lern-o-mat & (cd frontend && trunk serve --cargo-profile dev) & wait

test: woerterbuch
	@mkdir -p frontend/dist
	cargo test

pruefen:
	@mkdir -p frontend/dist
	cargo clippy --all-targets -- -D warnings
	cargo clippy -p frontend --target wasm32-unknown-unknown -- -D warnings

# Wörterbücher von LibreOffice (GPL/MPL), nach UTF-8 gewandelt. Nicht im Repo.
QUELLE := https://raw.githubusercontent.com/LibreOffice/dictionaries/master
woerterbuch: woerterbuch/de.dic woerterbuch/fr.dic woerterbuch/en.dic
woerterbuch/de.dic:
	mkdir -p woerterbuch
	curl -sSf $(QUELLE)/de/de_DE_frami.aff | iconv -f latin1 -t utf8 | sed 's/^SET ISO8859-1/SET UTF-8/' > woerterbuch/de.aff
	curl -sSf $(QUELLE)/de/de_DE_frami.dic | iconv -f latin1 -t utf8 > $@.neu && mv $@.neu $@
woerterbuch/fr.dic:
	mkdir -p woerterbuch
	curl -sSf -o woerterbuch/fr.aff $(QUELLE)/fr_FR/dictionaries/fr.aff
	curl -sSf -o $@ $(QUELLE)/fr_FR/dictionaries/fr.dic
woerterbuch/en.dic:
	mkdir -p woerterbuch
	curl -sSf -o woerterbuch/en.aff $(QUELLE)/en/en_GB.aff
	curl -sSf -o $@ $(QUELLE)/en/en_GB.dic

ki-start:
	ki/lokal.sh start
ki-stop:
	ki/lokal.sh stop
ki-status:
	ki/lokal.sh status

sauber:
	rm -rf target frontend/dist dist
