.DEFAULT_GOAL := run

.PHONY: install run dev web tauri build check test rust-check clean

install:
	npm install

run:
	npm run tauri dev

dev: run

web:
	npm run dev

tauri:
	npm run tauri dev

build:
	npm run build
	npm run tauri build

check:
	npm run build
	cargo check --manifest-path src-tauri/Cargo.toml

test:
	cargo test --manifest-path src-tauri/Cargo.toml

rust-check:
	cargo check --manifest-path src-tauri/Cargo.toml

clean:
	rm -rf dist node_modules src-tauri/target
