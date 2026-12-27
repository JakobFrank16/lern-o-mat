.PHONY: hilfe dev frontend geraet-ki pdf-leser binary-local starten test pruefen woerterbuch ki-start ki-stop ki-status sauber \
        binary deploy deploy-init deploy-upload deploy-dienst deploy-check deploy-rollback deploy-status deploy-logs deploy-restart \
        ki-server-binary ki-server-deploy ki-server-status ki-server-logs ki-server-zu ki-verbinden \
        sicherung-einrichten sicherung-jetzt sicherung-status sicherung-weg sicherung-oeffnen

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
	@echo "  make ki-verbinden  Windows-PC mit der KI auf dem vServer verbinden (in WSL)"
	@echo "  make ki-server-deploy  ai-connector auf den vServer bringen"
	@echo "  make sicherung-einrichten  jeden Tag eine Sicherung auf diesen Windows-PC holen"
	@echo "  make woerterbuch   Wörterbücher für die Textprüfung laden"

frontend: geraet-ki pdf-leser
	cd frontend && trunk build

# KI, die im Browser läuft (Apache 2.0). Nicht im Repo, dafür mit Prüfsumme. Zum Modell siehe frontend/oeffentlich/geraet-ki.js.
GKI := frontend/geraet-ki
WASM := https://raw.githubusercontent.com/mlc-ai/binary-mlc-llm-libs/031aa891fe09882276f106a580f29161fc1968e2/web-llm-models/v0_2_87/base
geraet-ki: $(GKI)/web-llm-0.2.89.js $(GKI)/qwen3.5-2b-031aa891.wasm
$(GKI)/web-llm-0.2.89.js:
	mkdir -p $(GKI)
	curl -sSfL -o $@.tgz https://registry.npmjs.org/@mlc-ai/web-llm/-/web-llm-0.2.89.tgz
	echo "26cfeff1c687dbe3257a6e41db86a1ea454644e05a928e05c66f6fc7cafffd4a  $@.tgz" | sha256sum -c -
	tar xzOf $@.tgz package/lib/index.js | sed '/^\/\/# sourceMappingURL=/d' > $@.neu && rm $@.tgz && mv $@.neu $@
$(GKI)/qwen3.5-2b-031aa891.wasm:
	mkdir -p $(GKI)
	curl -sSfL -o $@.neu $(WASM)/Qwen3.5-2B-q4f16_1_cs1k-webgpu.wasm
	echo "f3b3c89c5040e600982320307bf15431d6db3f2b719f1d42240df808a1803fd3  $@.neu" | sha256sum -c - && mv $@.neu $@

# Liest PDFs im Browser (pdf.js, Apache 2.0), damit ausgefüllte Probearbeiten auch als PDF eingelesen werden können.
PDFJS := frontend/pdf-leser
pdf-leser: $(PDFJS)/pdf-6.5.438.min.mjs
$(PDFJS)/pdf-6.5.438.min.mjs:
	mkdir -p $(PDFJS)
	curl -sSfL -o $@.tgz https://registry.npmjs.org/pdfjs-dist/-/pdfjs-dist-6.5.438.tgz
	echo "7461aefcd27c4ef0dd76f9ca5760f09466eb6b3f934432670c12132e7b3d6faa  $@.tgz" | sha256sum -c -
	tar xzOf $@.tgz package/legacy/build/pdf.worker.min.mjs > $(PDFJS)/pdf.worker-6.5.438.min.mjs
	tar xzOf $@.tgz package/legacy/build/pdf.min.mjs > $@.neu && rm $@.tgz && mv $@.neu $@

binary-local: frontend
	cargo build --release -p lern-o-mat
	mkdir -p dist && cp target/release/lern-o-mat dist/

starten: binary-local woerterbuch
	./dist/lern-o-mat

dev: woerterbuch geraet-ki pdf-leser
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
# Der Port 3008 steht in lern-o-mat.service, traefik-lern-o-mat.yml und lern-o-mat-deploy.
DEPLOY_HOST  ?= vServer
DEPLOY_DIR   := /opt/lern-o-mat
TRAEFIK_DIR  := /etc/traefik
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

# Beschränkte Schlüssel dürfen auf dem Server nur lern-o-mat-deploy ausführen (deploy/README.md)
# und bekommen für alles andere den Code 2. Dienst und Route bringt deshalb nur ein voller Zugang mit.
deploy-upload:
	@ssh $(DEPLOY_HOST) 'test -w /etc/systemd/system' 2>/dev/null; code=$$?; \
		if [ $$code = 0 ]; then $(MAKE) --no-print-directory deploy-dienst; \
		elif [ $$code = 2 ]; then echo "Beschränkter Zugang: Dienst und Route bleiben, wie sie sind"; \
		else echo "Keine Verbindung zu $(DEPLOY_HOST), prüfen mit: ssh $(DEPLOY_HOST) status"; exit 1; fi
	ssh $(DEPLOY_HOST) 'lern-o-mat-deploy ablegen programm' < dist/lern-o-mat-linux-x64
	@set -e; for f in de.aff de.dic fr.aff fr.dic en.aff en.dic; do \
		ssh $(DEPLOY_HOST) "lern-o-mat-deploy ablegen $$f" < woerterbuch/$$f; done
	ssh $(DEPLOY_HOST) 'lern-o-mat-deploy aktivieren'
	@$(MAKE) --no-print-directory deploy-check

# Nur mit vollem Zugang: Deploy-Skript, systemd-Dienst und Traefik-Route.
deploy-dienst:
	scp -q deploy/lern-o-mat/lern-o-mat-deploy $(DEPLOY_HOST):/usr/local/sbin/lern-o-mat-deploy.new
	scp -q deploy/lern-o-mat/lern-o-mat.service $(DEPLOY_HOST):/etc/systemd/system/lern-o-mat.service
	ssh $(DEPLOY_HOST) 'set -e; cd /usr/local/sbin; chmod 755 lern-o-mat-deploy.new; mv lern-o-mat-deploy.new lern-o-mat-deploy; \
		systemctl daemon-reload; systemctl enable --quiet lern-o-mat'
	scp -q deploy/lern-o-mat/traefik-lern-o-mat.yml $(DEPLOY_HOST):$(TRAEFIK_DIR)/dynamic/lern-o-mat.yml

deploy-check:
	@ssh $(DEPLOY_HOST) 'lern-o-mat-deploy gesund' \
		|| { echo "Der Dienst antwortet nicht, siehe make deploy-logs"; exit 1; }
	@for i in $$(seq 1 20); do curl -sf -o /dev/null $(APP_URL)/manifest.webmanifest && exit 0; sleep 1; done; \
		echo "$(APP_URL) antwortet nicht über Traefik"; exit 1
	@echo "läuft: $(APP_URL)"

deploy-rollback:
	ssh $(DEPLOY_HOST) 'lern-o-mat-deploy zurueck'
	@$(MAKE) --no-print-directory deploy-check

deploy-status:
	ssh $(DEPLOY_HOST) 'lern-o-mat-deploy status'

deploy-logs:
	ssh -t $(DEPLOY_HOST) 'lern-o-mat-deploy protokoll'

deploy-restart:
	ssh $(DEPLOY_HOST) 'lern-o-mat-deploy neustart'
	@$(MAKE) --no-print-directory deploy-check

# ai-connector auf dem vServer: vermittelt zum KI-Rechner zu Hause.
AIC_DIR  ?= ../ai-connector
AIC_DIST := $(CURDIR)/dist/ai-connector
AIC_ZIEL := /opt/ai-connector
AIC_URL  := https://ki.apps.diefranks.eu

ki-server-binary:
	$(MAKE) -C $(AIC_DIR) web console
	mkdir -p $(AIC_DIST)
	cd $(AIC_DIR) && v=$$(git describe --always --dirty) && export CGO_ENABLED=0 GOARCH=amd64 && \
		GOOS=linux go build -trimpath -ldflags "-s -w -X main.version=$$v" -o $(AIC_DIST)/ai-connector-server ./cmd/ai-connector-server && \
		GOOS=windows go build -trimpath -ldflags "-s -w -X main.version=$$v" -o $(AIC_DIST)/windows-amd64 ./cmd/ai-connector

ki-server-deploy: ki-server-binary
	ssh $(DEPLOY_HOST) 'set -e; id ai-connector >/dev/null 2>&1 || useradd --system --no-create-home --shell /usr/sbin/nologin ai-connector; \
		mkdir -p $(AIC_ZIEL)/tools/mlxlab; install -d -m 700 /etc/ai-connector'
	scp -q $(AIC_DIST)/ai-connector-server $(DEPLOY_HOST):$(AIC_ZIEL)/ai-connector-server.new
	scp -q $(AIC_DIST)/windows-amd64 $(DEPLOY_HOST):$(AIC_ZIEL)/tools/mlxlab/windows-amd64
	scp -q deploy/ai-connector/ai-connector.service $(DEPLOY_HOST):/etc/systemd/system/ai-connector.service
	ssh $(DEPLOY_HOST) 'set -e; cd $(AIC_ZIEL); chmod 755 ai-connector-server.new; chmod 644 tools/mlxlab/*; mv ai-connector-server.new ai-connector-server'
	ssh $(DEPLOY_HOST) 'bash -s' < deploy/ai-connector/einrichten.sh
	scp -q deploy/ai-connector/traefik-ai-connector.yml $(DEPLOY_HOST):$(TRAEFIK_DIR)/dynamic/ai-connector.yml
	@for i in $$(seq 1 20); do [ "$$(curl -s -o /dev/null -w '%{http_code}' $(AIC_URL)/api/worker/connect)" = 401 ] && exit 0; sleep 1; done; echo "$(AIC_URL) antwortet nicht"; exit 1
	@$(MAKE) --no-print-directory deploy-check

# Einmal, mit vollem Zugang: Konsole und Passwort-Anmeldung aus dem Internet nehmen.
ki-server-zu:
	DEPLOY_HOST=$(DEPLOY_HOST) AIC_URL=$(AIC_URL) bash deploy/ai-connector/schliessen.sh

ki-server-status:
	ssh $(DEPLOY_HOST) 'systemctl status ai-connector --no-pager -n 5'

ki-server-logs:
	ssh -t $(DEPLOY_HOST) 'journalctl -u ai-connector -f -n 100'

# Auf dem Windows-PC, aus WSL. CODE=… aus der App oder ohne, dann fragt das Skript. ARGS=-Status, -Neu oder -Trennen; siehe docs/ki-verbindung.md.
ki-verbinden:
	@command -v powershell.exe >/dev/null || { echo "Nur auf dem Windows-PC (WSL). Ohne WSL: docs/ki-verbindung.md"; exit 1; }
	@skript="$$(wslpath -w ki/verbinden.ps1)"; cd /mnt/c && powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$$skript" $(if $(CODE),-Code $(CODE)) $(ARGS)

# Tägliche Sicherung auf dem Windows-PC, aus WSL. CODE=… aus der App oder ohne, dann fragt das Skript.
SICHERN = @command -v powershell.exe >/dev/null || { echo "Nur auf dem Windows-PC (WSL)."; exit 1; }; \
	skript="$$(wslpath -w sicherung/sicherung.ps1)"; cd /mnt/c && powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$$skript"
sicherung-einrichten:
	$(SICHERN) $(if $(CODE),-Code $(CODE)) $(ARGS)
sicherung-jetzt:
	$(SICHERN) -Jetzt
sicherung-status:
	$(SICHERN) -Status
sicherung-weg:
	$(SICHERN) -Weg

# Macht aus einer Sicherung wieder eine Datenbank. Fragt nach dem Code vom Papier.
sicherung-oeffnen:
	@test -n "$(DATEI)" -a -n "$(ZIEL)" || { echo "make sicherung-oeffnen DATEI=….lomsich ZIEL=neu.db"; exit 1; }
	@mkdir -p frontend/dist
	@cargo run -q --release -p lern-o-mat -- sicherung-oeffnen "$(DATEI)" "$(ZIEL)"
