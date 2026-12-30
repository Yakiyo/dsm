#!/bin/bash

set -e

OS=$(echo `uname -s`|tr '[:upper:]' '[:lower:]')

case "$OS" in
    mingw*) OS='windows';;
    msys*) OS='windows';;
esac

VERSION="latest"
INSTALL_DIR="$HOME/.dsm"
FILENAME=""
# Used if there is no release for FILENAME, which is the case for arm64 before v1.1.0
FALLBACK=""

show_help() {
  echo "dsm installation script"
  echo ""
  echo "USAGE:"
  echo "  ./install.sh [OPTIONS]"
  echo ""
  echo "OPTIONS:"
  echo "  -d, --install-dir Directory to install to."
  echo "  -s, --skip-shell Skip shell setup"
  echo "  -v, --version The version of dsm to install"
  echo "  -F, --filename Manually override the filename of dsm to use."
  echo ""
  echo "For any queries, help or bug, please open an issue at https://github.com/Yakiyo/dsm/issues"

  exit 0
}

clap() {
  while [[ $# -gt 0 ]]; do
    key="$1"

    case $key in
    -h | --help)
      show_help
      ;;
    -d | --install-dir)
      INSTALL_DIR="$2"
      shift
      shift
      ;;
    -s | --skip-shell)
      SKIP_SHELL="true"
      shift
      ;;
    -v | --version)
      VERSION="v$2"
      shift
      shift
      ;;
    -F | --filename)
      FILENAME="$2"
      shift
      shift
      ;;
    *)
      echo "Unrecognized argument $key. Use the '--help' flag to see usage"
      exit 1
      ;;
    esac
  done
}

# Duct taped this to somewhat work
filename() {
  if [ "$OS" = "linux" ]; then
    case "$(uname -m)" in
      arm | armv7*)
        FILENAME="arm-unknown-linux-gnueabihf"
        ;;
      aarch64 | arm64)
        FILENAME="aarch64-unknown-linux-musl"
        ;;
      x86_64 | amd64)
        FILENAME="x86_64-unknown-linux-musl"
        ;;
      *)
        echo "There is no pre-built version of dsm for $(uname -m). Try installing it with 'cargo install dsm'."
        exit 1
        ;;
    esac
  elif [ "$OS" = "darwin" ]; then
    # uname says x86_64 if the shell itself runs in rosetta, sysctl doesnt
    if [ "$(uname -m)" = "arm64" ] || [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = "1" ]; then
      FILENAME="aarch64-apple-darwin"
      FALLBACK="x86_64-apple-darwin"
    else
      FILENAME="x86_64-apple-darwin"
    fi
  elif [ "$OS" = "windows" ]; then
    # git bash can be an emulated x86_64 program too, but has the real arch in the system name
    case "$(uname -s)-$(uname -m)" in
      *ARM64* | *aarch64*)
        FILENAME="aarch64-pc-windows-msvc.exe"
        FALLBACK="x86_64-pc-windows-msvc.exe"
        ;;
      *)
        FILENAME="x86_64-pc-windows-msvc.exe"
        ;;
    esac
  else
    echo "OS $OS is not supported."
    echo "If you think that's a bug - please file an issue to https://github.com/Yakiyo/dsm/issues"
    exit 1
  fi
}

fetch() {
  FILE="dsm-$1"
  if [ "$VERSION" = "latest" ]; then
    URL="https://github.com/Yakiyo/dsm/releases/latest/download/$FILE"
  else
    URL="https://github.com/Yakiyo/dsm/releases/download/$VERSION/$FILE"
  fi
  echo "Downloading from $URL ...."
  curl --progress-bar --fail -L "$URL" -o "$TMP/$FILE"
}

download () {
  TMP=$(mktemp -d)
  mkdir -p "$INSTALL_DIR" &>/dev/null

  if ! fetch "$FILENAME"; then
    if [ -z "$FALLBACK" ] || ! fetch "$FALLBACK"; then
      echo "Download failed.  Check that the release/filename are correct."
      exit 1
    fi
    echo "This release has no arm64 version, installed the x86_64 one instead."
  fi
  
  EXE=""
  if [ "$OS" = "windows" ]; then 
    EXE=".exe"
  fi

  mv "$TMP/$FILE" "$INSTALL_DIR/dsm$EXE"

  chmod u+x "$INSTALL_DIR/dsm$EXE"
}

ensure_dir () {
  local CONTAINING_DIR
  CONTAINING_DIR="$(dirname "$1")"
  if [ ! -d "$CONTAINING_DIR" ]; then
    echo " >> Creating directory $CONTAINING_DIR"
    mkdir -p "$CONTAINING_DIR"
  fi
}

# Courtesy of https://github.com/Schniz/fnm/blob/master/.ci/install.sh
setup_shell() {
  CURRENT_SHELL="$(basename "$SHELL")"

  if [ "$CURRENT_SHELL" = "zsh" ]; then
    CONF_FILE=${ZDOTDIR:-$HOME}/.zshrc
    ensure_dir "$CONF_FILE"
    echo "Installing for Zsh. Appending the following to $CONF_FILE:"
    echo ""
    echo '  # dsm'
    echo '  export PATH="'"$INSTALL_DIR"':$PATH"'
    echo '  eval "`dsm env zsh`"'

    echo '' >>$CONF_FILE
    echo '# dsm' >>$CONF_FILE
    echo 'export PATH="'$INSTALL_DIR':$PATH"' >>$CONF_FILE
    echo 'eval "`dsm env zsh`"' >>$CONF_FILE

  elif [ "$CURRENT_SHELL" = "fish" ]; then
    CONF_FILE=$HOME/.config/fish/conf.d/dsm.fish
    ensure_dir "$CONF_FILE"
    echo "Installing for Fish. Appending the following to $CONF_FILE:"
    echo ""
    echo '  # dsm'
    echo '  set PATH "'"$INSTALL_DIR"'" $PATH'
    echo '  dsm env fish | source'

    echo '# dsm' >>$CONF_FILE
    echo 'set PATH "'"$INSTALL_DIR"'" $PATH' >>$CONF_FILE
    echo 'dsm env fish | source' >>$CONF_FILE

  elif [ "$CURRENT_SHELL" = "bash" ]; then
    if [ "$OS" = "darwin" ]; then
      CONF_FILE=$HOME/.profile
    else
      CONF_FILE=$HOME/.bashrc
    fi
    ensure_dir "$CONF_FILE"
    echo "Installing for Bash. Appending the following to $CONF_FILE:"
    echo ""
    echo '  # dsm'
    echo '  export PATH="'"$INSTALL_DIR"':$PATH"'
    echo '  eval "`dsm env bash`"'

    echo '' >>$CONF_FILE
    echo '# dsm' >>$CONF_FILE
    echo 'export PATH="'"$INSTALL_DIR"':$PATH"' >>$CONF_FILE
    echo 'eval "`dsm env bash`"' >>$CONF_FILE

  else
    echo "Could not infer shell type. Please set up manually."
    exit 1
  fi

  echo ""
  echo "In order to apply the changes, open a new terminal or run the following command:"
  echo ""
  echo "  source $CONF_FILE"
}

clap "$@"
if [ -z "$FILENAME" ]; then
  filename
fi
download
if [ "$SKIP_SHELL" != "true" ]; then
  setup_shell
fi
