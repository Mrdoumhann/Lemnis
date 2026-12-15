UUID = lemnis@mrdoumhann.github.io
.DEFAULT_GOAL := test

# lib/savedThemes.js, the themes Lemnis offers, from those saved in the editor.
saved-themes:
	python3 -B tools/theme-editor/export.py

test: saved-themes
	gjs -m tests/geometry.test.js
	gjs -m tests/shaders.js
	python3 -B tests/theme_store.py

# The copy for GitHub, with the YouTube widget.
pack: test
	mkdir -p dist
	gnome-extensions pack --force --extra-source=lib --extra-source=icons \
		--extra-source=assets --extra-source=editor --extra-source=apps \
		--extra-source=LICENSE --extra-source=NOTICE --out-dir=dist .

# The copy for extensions.gnome.org, without it: dist/ego/.
pack-ego: test
	tools/pack-ego.sh

.PHONY: saved-themes test pack pack-ego dev vm themes thumbnails headless

# Every scenario in tools/headless/scenarios, each in a headless GNOME Shell of
# its own; S=name runs one.
headless:
	tools/headless/run.sh $(S)

dev: saved-themes
	./tools/dev.sh

# Lemnis without GNOME, in a virtual computer in a window; again, with the
# window open, puts the new Lemnis in it.
vm:
	python3 -B core/vm/dev.py

# The theme editor, in the browser; what it saves goes to themes/curated.json.
themes:
	python3 tools/theme-editor/server.py

# The pictures of the moving backgrounds shown in the settings.
thumbnails: saved-themes
	./tools/thumbnails/make.sh
