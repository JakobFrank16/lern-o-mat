.PHONY: hilfe dev frontend binary-local starten test pruefen woerterbuch ki-start ki-stop ki-status sauber \
        binary deploy deploy-init deploy-upload deploy-check deploy-rollback deploy-status deploy-logs deploy-restart

# rustup aus Homebrew liegt nicht im PATH, die eigene Rust-Fassung von Homebrew kann kein WebAssembly.
export PATH := $(HOME)/.local/bin:$(HOME)/.cargo/bin:/opt/homebrew/opt/rustup/bin:$(PATH)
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
	@echo "  make binary        dist/lern-o-mat-linux-x64 für den vServer"
	@echo "  make deploy        auf den vServer bringen (siehe deploy/README.md)"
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

# vServer: ein Programm unter systemd hinter Traefik, siehe deploy/README.md.
# Der Port muss zu lern-o-mat.service und traefik-lern-o-mat.yml passen.
DEPLOY_HOST  ?= vServer
DEPLOY_DIR   := /opt/lern-o-mat
TRAEFIK_DIR  := /etc/traefik
SERVICE_PORT := 3008
APP_URL      := https://lern-o-mat.apps.diefranks.eu
LINUX        := x86_64-unknown-linux-gnu

# Die Zahl ist die älteste glibc, mit der das Programm läuft.
binary: frontend
	cargo zigbuild --release -p lern-o-mat --target $(LINUX).2.39
	mkdir -p dist && cp target/$(LINUX)/release/lern-o-mat dist/lern-o-mat-linux-x64

deploy-init:
	ssh $(DEPLOY_HOST) 'set -e; systemctl is-active --quiet traefik; test -d $(TRAEFIK_DIR)/dynamic; \
		id lern-o-mat >/dev/null 2>&1 || useradd --system --no-create-home --shell /usr/sbin/nologin lern-o-mat; \
		mkdir -p $(DEPLOY_DIR)/woerterbuch; install -d -m 700 /etc/lern-o-mat'

deploy: binary woerterbuch
	@$(MAKE) --no-print-directory deploy-upload

deploy-upload:
	scp -q dist/lern-o-mat-linux-x64 $(DEPLOY_HOST):$(DEPLOY_DIR)/lern-o-mat.new
	scp -q woerterbuch/*.aff woerterbuch/*.dic $(DEPLOY_HOST):$(DEPLOY_DIR)/woerterbuch/
	scp -q deploy/lern-o-mat/lern-o-mat.service $(DEPLOY_HOST):/etc/systemd/system/lern-o-mat.service
	ssh $(DEPLOY_HOST) 'set -e; cd $(DEPLOY_DIR); chmod 755 lern-o-mat.new; chmod 644 woerterbuch/*; \
		if [ -f lern-o-mat ]; then mv -f lern-o-mat lern-o-mat.prev; fi; mv lern-o-mat.new lern-o-mat; \
		systemctl daemon-reload; systemctl enable --quiet lern-o-mat; systemctl restart lern-o-mat'
	scp -q deploy/lern-o-mat/traefik-lern-o-mat.yml $(DEPLOY_HOST):$(TRAEFIK_DIR)/dynamic/lern-o-mat.yml
	@$(MAKE) --no-print-directory deploy-check

deploy-check:
	@ssh $(DEPLOY_HOST) 'for i in $$(seq 1 30); do curl -sf -o /dev/null http://127.0.0.1:$(SERVICE_PORT)/api/gesund && exit 0; sleep 0.5; done; exit 1' \
		|| { echo "Der Dienst antwortet nicht, siehe make deploy-logs"; exit 1; }
	@for i in $$(seq 1 20); do curl -sf -o /dev/null $(APP_URL)/manifest.webmanifest && exit 0; sleep 1; done; \
		echo "$(APP_URL) antwortet nicht über Traefik"; exit 1
	@echo "läuft: $(APP_URL)"

deploy-rollback:
	ssh $(DEPLOY_HOST) 'set -e; cd $(DEPLOY_DIR); test -f lern-o-mat.prev || { echo "Es gibt keine vorige Fassung"; exit 1; }; \
		mv lern-o-mat lern-o-mat.tmp; mv lern-o-mat.prev lern-o-mat; mv lern-o-mat.tmp lern-o-mat.prev; systemctl restart lern-o-mat'
	@$(MAKE) --no-print-directory deploy-check

deploy-status:
	ssh $(DEPLOY_HOST) 'systemctl status lern-o-mat --no-pager -n 0; free -m; df -h /'

deploy-logs:
	ssh -t $(DEPLOY_HOST) 'journalctl -u lern-o-mat -f -n 100'

deploy-restart:
	ssh $(DEPLOY_HOST) 'systemctl restart lern-o-mat'
	@$(MAKE) --no-print-directory deploy-check
