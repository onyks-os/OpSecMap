# ---------------------------------------------------------------------------
# project.mk — targets that exist only in this project.
# ---------------------------------------------------------------------------

.PHONY: package-flatpak-app flatpak-app-sources sbom-flatpak-app check-app-version

# The egui desktop app (app/), packaged as its own Flatpak. It reuses the CLI's
# pinned flatpak-cargo-generator (make/features/pkg-flatpak-rust.mk), run on
# the app's lock file.
FLATPAK_APP_APP_ID   := io.github.onyks_os.OpSecMap.App
FLATPAK_APP_MANIFEST := packaging/flatpak-app/$(FLATPAK_APP_APP_ID).yml

##@ Distribution packages

package-flatpak-app: flatpak-app-sources ## Build dist/opsecmap-app-<version>.flatpak, the egui app (needs flatpak-builder)
	@command -v flatpak-builder >/dev/null 2>&1 || { echo "!!! flatpak-builder not found."; exit 1; }
	@echo "==> [$(PROJECT_SHORT)] Building the app's Flatpak..."
	@flatpak-builder --user --install-deps-from=flathub --force-clean --disable-rofiles-fuse \
		--state-dir=.flatpak-builder --repo=.flatpak-repo build-flatpak-app $(FLATPAK_APP_MANIFEST)
	@mkdir -p $(DIST_DIR)
	@flatpak build-bundle --runtime-repo=$(FLATPAK_REMOTE) .flatpak-repo \
		$(DIST_DIR)/$(PROJECT_DIST)-app-$(VERSION).flatpak $(FLATPAK_APP_APP_ID)
	@echo "==> [$(PROJECT_SHORT)] Checking what the bundle installs..."
	@test -x build-flatpak-app/files/bin/opsecmap-app
	@if command -v desktop-file-validate >/dev/null 2>&1; then \
		desktop-file-validate build-flatpak-app/files/share/applications/$(FLATPAK_APP_APP_ID).desktop; \
	else echo "--- desktop-file-validate not found: desktop file not validated"; fi
	@if command -v appstreamcli >/dev/null 2>&1; then \
		appstreamcli validate --no-net build-flatpak-app/files/share/metainfo/$(FLATPAK_APP_APP_ID).metainfo.xml; \
	else echo "--- appstreamcli not found: metainfo not validated"; fi

flatpak-app-sources: packaging/flatpak-app/cargo-sources.json

packaging/flatpak-app/cargo-sources.json: app/Cargo.lock
	@echo "==> [$(PROJECT_SHORT)] Listing the app's crates for the offline Flatpak build..."
	@mkdir -p .cache
	@curl -sSfL -o .cache/flatpak-cargo-generator.py "$(FLATPAK_CARGO_GENERATOR)"
	@echo "$(FLATPAK_CARGO_GENERATOR_SHA256)  .cache/flatpak-cargo-generator.py" | sha256sum --check --quiet
	@test -x $(FLATPAK_VENV)/bin/python || { python3 -m venv $(FLATPAK_VENV) \
		&& $(FLATPAK_VENV)/bin/python -m pip install --quiet --disable-pip-version-check "aiohttp==3.14.3" "tomlkit==0.15.1"; }
	@$(FLATPAK_VENV)/bin/python .cache/flatpak-cargo-generator.py app/Cargo.lock -o $@

# The app has its own lock file, so its SBOM lists the app's crates, not the CLI's.
sbom-flatpak-app: ## SBOM of the app's Flatpak in dist/
	@$(MAKE) --no-print-directory sbom-files FILES="$(DIST_DIR)/$(PROJECT_DIST)-app-$(VERSION).flatpak" \
		SBOM_ARGS="--cargo --cargo-dir app --name $(PROJECT_DIST)-app"

# The app is released with the CLI, under the same version.
check-app-version:
	@grep -qx 'version = "$(VERSION)"' app/Cargo.toml \
		|| { echo "!!! app/Cargo.toml does not have version $(VERSION)."; exit 1; }
	@grep -q '<release version="$(VERSION)"' packaging/flatpak-app/$(FLATPAK_APP_APP_ID).metainfo.xml \
		|| { echo "!!! The app's metainfo has no release $(VERSION)."; exit 1; }

release-check: check-app-version
