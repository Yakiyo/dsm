# dsm

## 1.1.0

### Minor Changes

- ea4be77: get available versions for `ls-remote` directly from google's sdk archive instead of dinx. refresh them daily, sort them and fall back to the saved list when offline
- 1958dce: support manually setting the location of bin directory and fallback to legacy/default path f unspecified
- b946993: verify the checksum of downloaded sdks. can be turned off with `--ignore-checksum`
- 19f399d: add arm64 builds for linux, macos and windows. the install scripts now pick them automatically

### Patch Changes

- c36b1d4: possible fixes to windows path issue
- bdfe7a3: migrate to the rust 2024 edition. building from source now needs rust 1.88 or newer
- d3698fa: fix `ls` and `uninstall` failing when no alias was ever created
- 82f4c39: fix `dsm env` output for git bash and command prompt, and for paths with special characters. export `DSM_BIN` when a custom bin dir is used
- c9f1c9f: fix `use` not accepting aliases, and aliases with uppercase letters not being found
- 1ad36f9: fix installed sdks not being executable on linux and macos
- 7200120: remove aliases and the bin link of a version when uninstalling it
- 3392470: fix old dev versions like `1.11.0-dev.3.0` being treated as the stable version. reject invalid versions and unknown `latest-*` channels. sort `ls` output
- 10d8f9a: Better logging utilities using `log` and `env_logger`
- 51bc4ff: fix 32 bit builds rejecting every command because of wrong arch names. support riscv64
- 17d950a: fix `alias`, `unalias` and `use` deleting directories that are not links created by dsm
- 518a8d8: add progress bar when extrating archive
- 98f73e0: Rename colors env to DSM_NO_COLOR
- 9541e0b: refactor handling of directories
- 55e1397: warn when uninstalling the active version

## 1.0.2

### Patch Changes

- aa9d43b: use macos for platform name in url schemes

## 1.0.1

### Patch Changes

- e206502: fix issues with paths not showing correctly on bash like terminal on windows (?)
- a4b43b7: Remove default alias
- a4b43b7: Support aliases and latest format in uninstall

## 1.0.0

### Major Changes

- 490ac52: First stable release (v1.0.0)

### Patch Changes

- dfbce19: handle ensuring dsm dir better. print which dir actually throwed the error
- dfbce19: Support sdk channels in latest. latest/dev or latest-beta patterns are now supported.
- ef86c8a: clean up aliases after uninstalling
- 7cc2504: Print necessary config envs of dsm when `dsm env` is used alongside bin path
- 53fca11: create subcommand for checking new available versions of the app from gh
- 4130af5: Shell script to install dsm
- 0085fba: Generate completion scripts in runtime via the completions subcommand

## 0.1.2

### Patch Changes

- 88f1e27: Handle unexpected panics
- 88f1e27: Better list command. print associated aliases alongside versions
- 88f1e27: Default subcommand for setting and viewing default versions. automatically set new installation as default if no prior one exists
- 88f1e27: Support aliases. aliases ca now be created and removed using the `alias` and `unalias` commands
- 88f1e27: Better version handling. Take aliases as well semvers as inputs

## 0.1.1

- More updates

## 0.1.0

- Inital version
