# Justfile - Task runner for Skribo

# Configuración
export SHELL := "bash"
export SHELLOPTS := "pipefail:errexit:nounset"

# Variables
CARGO := "cargo"
CARGO_FLAGS := "--locked"
BUILD_PROFILE := "release"
BACKUP_PATH := "/data/backups/skribo-$(date +%F).db"

# =============================================================================
# Build
# =============================================================================

# Compilar en modo debug
dev:
	{{CARGO}} build {{CARGO_FLAGS}}

# Compilar en modo release
build:
	{{CARGO}} build {{CARGO_FLAGS}} --profile {{BUILD_PROFILE}}

# Compilar frontend admin-ui y luego backend (orden correcto para rust-embed)
ui:
	cd admin-ui && npm ci && npm run build

release: ui build

# =============================================================================
# Development
# =============================================================================

# Servidor de desarrollo con recarga (requiere cargo-watch)
watch:
	{{CARGO}} watch -x "build" -x "run -- serve"

# Servidor de desarrollo simple
run:
	{{CARGO}} run -- serve

# Dev server de la UI con HMR (Vite). Proxy al backend debug en :8080
ui-dev:
	cd admin-ui && npm run dev

# Instalar dependencias de la UI
ui-install:
	cd admin-ui && npm ci

# =============================================================================
# Testing & Quality
# =============================================================================

# Ejecutar todos los tests
test:
	{{CARGO}} test {{CARGO_FLAGS}}

# Tests de un módulo específico
test-db:
	{{CARGO}} test {{CARGO_FLAGS}} db

test-http:
	{{CARGO}} test {{CARGO_FLAGS}} http

# Linting (clippy con warnings como errores)
lint:
	{{CARGO}} clippy {{CARGO_FLAGS}} -- -D warnings

# Formato
fmt:
	{{CARGO}} fmt {{CARGO_FLAGS}} --check

# Formato (aplicar correcciones)
fmt-fix:
	{{CARGO}} fmt {{CARGO_FLAGS}}

# Type-check
check:
	{{CARGO}} check {{CARGO_FLAGS}}

# =============================================================================
# Database
# =============================================================================

# Aplicar migraciones (up|down|status; por defecto up)
migrate action="up":
	{{CARGO}} run -- migrate {{action}}

# Backup de la BD
backup:
	{{CARGO}} run -- backup --output {{BACKUP_PATH}}

# Reindexar (FTS5, TOCs, OpenGist, HTML)
reindex:
	{{CARGO}} run -- reindex

# =============================================================================
# Docker / Container
# =============================================================================

# Construir imagen con podman
podman-build:
	podman build -t skribo:local -f Containerfile .

# Construir imagen con docker
docker-build:
	docker build -t skribo:local -f Containerfile .

# =============================================================================
# Utilities
# =============================================================================

# Limpiar artefactos de build
clean:
	{{CARGO}} clean
	rm -rf admin-ui/dist admin-ui/node_modules

# Verificar que el binario funciona (health check)
health-check:
	@timeout 10s {{CARGO}} run -- serve & sleep 3 && curl -f http://localhost:8080/health && pkill -f "skribo serve" || true
