#!/bin/sh
# From WSL: build and run the Windows version (real GPU). Same arguments as
# run.cmd: nothing = editor, "game", "test".
cd "$(dirname "$0")" || exit 1
case "$(pwd -P)" in
    /mnt/?/*) exec cmd.exe /c run.cmd "$@" ;;
    *) echo "The repo must be on a Windows drive (/mnt/c, /mnt/d...) for this." >&2; exit 1 ;;
esac
