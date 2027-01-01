#!/usr/bin/env bash
# Launches the isolated p3r-niri Wayland session, initializes session env/IME/hooks,
# runs the Quickshell desktop layer (wallpaper + HUD + lockscreen + OSD),
# supervises p3r-daemon with crash-loop fallback, or handles desktop keybind helpers.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"

if [[ ":$PATH:" != *":/usr/local/bin:"* ]]; then
  export PATH="/usr/local/bin:$PATH"
fi

# The card the owner chose for the menu and the shell; one word in a file, so that it holds at every login.
if [[ -z "${P3R_GPU:-}" && -r "${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/gpu" ]]; then
  chosen_gpu=""
  IFS= read -r chosen_gpu < "${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/gpu" || true
  case "$chosen_gpu" in
    intel | amd | nvidia | software) export P3R_GPU="$chosen_gpu" ;;
    *) echo "p3r-niri-session: ~/.config/p3r-desktop/gpu should say intel, amd, nvidia or software" >&2 ;;
  esac
fi

find_daemon_bin() {
  if [[ -n "${P3R_DAEMON_BIN:-}" ]]; then
    echo "$P3R_DAEMON_BIN"
  elif command -v p3r-daemon >/dev/null 2>&1; then
    command -v p3r-daemon
  elif [[ -x "$ROOT/target/release/p3r-daemon" ]]; then
    echo "$ROOT/target/release/p3r-daemon"
  else
    echo "p3r-daemon"
  fi
}

find_share_dir() {
  if [[ -n "${P3R_SHARE_DIR:-}" ]]; then
    echo "$P3R_SHARE_DIR"
  elif [[ -d "/usr/local/share/p3r-desktop" ]]; then
    echo "/usr/local/share/p3r-desktop"
  else
    echo "$ROOT/session"
  fi
}

find_niri_config() {
  if [[ -n "${P3R_NIRI_CONFIG:-}" ]]; then
    echo "$P3R_NIRI_CONFIG"
  elif [[ -f "/usr/local/share/p3r-desktop/p3r-niri.kdl" ]]; then
    echo "/usr/local/share/p3r-desktop/p3r-niri.kdl"
  else
    echo "$ROOT/session/p3r-niri.kdl"
  fi
}

find_shell_dir() {
  local share
  share="$(find_share_dir)"
  if [[ -n "${P3R_SHELL_DIR:-}" ]]; then
    echo "$P3R_SHELL_DIR"
  elif [[ -d "$share/p3r-shell" ]]; then
    echo "$share/p3r-shell"
  else
    echo "$ROOT/shell/p3r-shell"
  fi
}

# The wallpaper the owner is using now: the path the Mizu shell remembers, if the file is still there.
current_wallpaper() {
  local state="${XDG_CACHE_HOME:-$HOME/.cache}/mizu/state/wallpaper" path=""
  [[ -f "$state" ]] || return 0
  IFS= read -r path <"$state" || true
  if [[ -n "$path" && -f "$path" ]]; then
    echo "$path"
  fi
}

find_wallpaper() {
  local share own
  share="$(find_share_dir)"
  own="$(current_wallpaper)"
  if [[ -n "${P3R_WALLPAPER:-}" ]]; then
    echo "$P3R_WALLPAPER"
  elif [[ -f "$share/wallpaper.png" ]]; then
    echo "$share/wallpaper.png"
  elif [[ -n "$own" ]]; then
    echo "$own"
  else
    echo ""
  fi
}

find_mako_config() {
  local share
  share="$(find_share_dir)"
  if [[ -n "${P3R_MAKO_CONFIG:-}" ]]; then
    echo "$P3R_MAKO_CONFIG"
  elif [[ -f "$share/p3r-mako.conf" ]]; then
    echo "$share/p3r-mako.conf"
  else
    echo "$ROOT/session/p3r-mako.conf"
  fi
}

find_kitty_config() {
  local share
  share="$(find_share_dir)"
  if [[ -n "${P3R_KITTY_CONFIG:-}" ]]; then
    echo "$P3R_KITTY_CONFIG"
  elif [[ -f "$share/p3r-kitty.conf" ]]; then
    echo "$share/p3r-kitty.conf"
  else
    echo "$ROOT/session/p3r-kitty.conf"
  fi
}

find_intel_icd() {
  local -a found=()
  local dir f
  for dir in /etc/vulkan/icd.d /usr/share/vulkan/icd.d; do
    [[ -d "$dir" ]] || continue
    for f in "$dir"/intel_icd*.json; do
      [[ -f "$f" ]] && found+=("$f")
    done
  done
  if (( ${#found[@]} > 0 )); then
    local IFS=":"
    echo "${found[*]}"
  fi
}

# PCI vendors of the graphics cards the shell may use, one per line.
gpu_vendors() {
  case "${P3R_GPU:-}" in
    intel) echo 0x8086; return ;;
    amd) echo 0x1002; return ;;
    nvidia) echo 0x10de; return ;;
  esac
  cat "${P3R_DRM_DIR:-/sys/class/drm}"/card*/device/vendor 2>/dev/null | sort -u || true
}

# "DIR NAME" of the PAM service that checks a password: its name differs between distributions.
find_pam_service() {
  local -a dirs=()
  read -r -a dirs <<< "${P3R_PAM_DIRS:-/etc/pam.d /usr/lib/pam.d}"
  local name dir
  for name in system-auth common-auth; do
    for dir in "${dirs[@]}"; do
      if [[ -f "$dir/$name" ]]; then
        echo "$dir $name"
        return 0
      fi
    done
  done
}

state_log_dir() {
  local d="${XDG_STATE_HOME:-$HOME/.local/state}/p3r-desktop"
  mkdir -p "$d"
  echo "$d"
}

export_session_env() {
  export XDG_CURRENT_DESKTOP="niri"
  export XDG_SESSION_TYPE="wayland"
  # GTK takes the input method from Wayland. /etc/environment may set this for other desktops; here fcitx5 warns of it.
  unset GTK_IM_MODULE
  if command -v fcitx5 >/dev/null 2>&1; then
    export QT_IM_MODULE="${QT_IM_MODULE:-fcitx}" XMODIFIERS="${XMODIFIERS:-@im=fcitx}" SDL_IM_MODULE="${SDL_IM_MODULE:-fcitx}"
  fi
  export QT_QPA_PLATFORM="${QT_QPA_PLATFORM:-wayland;xcb}"
  export ELECTRON_OZONE_PLATFORM_HINT="${ELECTRON_OZONE_PLATFORM_HINT:-auto}"
  # A kitty started from the menu looks like the one of Mod+Return, unless the owner has settings of their own.
  [[ -f "${XDG_CONFIG_HOME:-$HOME/.config}/kitty/kitty.conf" ]] || use_kitty_dir
}

# Where kitty looks for kitty.conf and the picture named in it.
use_kitty_dir() {
  local dir
  dir="$(dirname "$(find_kitty_config)")/kitty"
  [[ ! -f "$dir/kitty.conf" ]] || export KITTY_CONFIG_DIRECTORY="$dir"
}

pick_terminal_cmd() {
  local kitty_cfg
  kitty_cfg="$(find_kitty_config)"
  for cand in "${TERMINAL:-}" kitty ghostty alacritty foot wezterm xterm; do
    if [[ -n "$cand" ]] && command -v "${cand%% *}" >/dev/null 2>&1; then
      if [[ "$cand" == "kitty" && -f "$kitty_cfg" ]]; then
        echo "kitty -c $kitty_cfg"
      else
        echo "$cand"
      fi
      return 0
    fi
  done
  return 1
}

send_shell_ipc() {
  local msg="$1"
  local sock="${XDG_RUNTIME_DIR:-/tmp}/p3r-shell.sock"
  [[ -S "$sock" ]] || return 1
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$sock" "$msg" <<'PY' >/dev/null 2>&1
import socket, sys
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(1.0)
s.connect(sys.argv[1])
s.sendall((sys.argv[2] + "\n").encode("utf-8"))
s.close()
PY
    return $?
  fi
  return 1
}

shell_available() {
  command -v "${P3R_QUICKSHELL_BIN:-quickshell}" >/dev/null 2>&1 && [[ -f "$(find_shell_dir)/shell.qml" ]]
}

mako_pid=""
start_mako() {
  [[ "${P3R_SKIP_MAKO:-0}" != "1" ]] && command -v mako >/dev/null 2>&1 || return 0
  local mako_cfg state_dir
  mako_cfg="$(find_mako_config)"
  state_dir="$(state_log_dir)"
  if [[ -f "$mako_cfg" ]]; then
    mako -c "$mako_cfg" >>"$state_dir/mako.log" 2>&1 &
  else
    mako >>"$state_dir/mako.log" 2>&1 &
  fi
  mako_pid=$!
}

startup_init() {
  export_session_env
  local state_dir
  state_dir="$(state_log_dir)"

  local -a sync_vars=(
    PATH
    WAYLAND_DISPLAY
    NIRI_SOCKET
    XDG_CURRENT_DESKTOP
    XDG_SESSION_TYPE
    QT_IM_MODULE
    XMODIFIERS
    SDL_IM_MODULE
    QT_QPA_PLATFORM
    ELECTRON_OZONE_PLATFORM_HINT
  )

  if command -v dbus-update-activation-environment >/dev/null 2>&1 && [[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]]; then
    dbus-update-activation-environment --systemd "${sync_vars[@]}" >/dev/null 2>&1 || true
  fi
  if command -v systemctl >/dev/null 2>&1; then
    # Empty, not unset: the user manager got the variable at its own start, and unset-environment leaves that one.
    systemctl --user set-environment GTK_IM_MODULE= >/dev/null 2>&1 || true
    systemctl --user import-environment "${sync_vars[@]}" >/dev/null 2>&1 || true
  fi

  if [[ "${P3R_SKIP_FCITX5:-0}" != "1" ]] && command -v fcitx5 >/dev/null 2>&1; then
    # Never --replace: systemd's autostart starts an fcitx5 at the same login. While the replaced one is still
    # connected niri gives the input method to neither, and no text field gets one. Without it the later one leaves.
    fcitx5 -d >/dev/null 2>&1 &
  fi

  # The shell shows notifications itself. mako speaks only where there is no shell, or after it gave up (run_shell).
  shell_available || start_mako

  if [[ "${P3R_SKIP_POLKIT:-0}" != "1" ]]; then
    local agent
    for agent in /usr/lib/polkit-kde-authentication-agent-1 /usr/libexec/polkit-kde-authentication-agent-1 \
      /usr/libexec/kf6/polkit-kde-authentication-agent-1 /usr/lib/*/libexec/polkit-kde-authentication-agent-1 \
      /usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1 /usr/libexec/polkit-gnome-authentication-agent-1 \
      /usr/lib/mate-polkit/polkit-mate-authentication-agent-1 /usr/libexec/polkit-mate-authentication-agent-1; do
      if [[ -x "$agent" ]]; then
        "$agent" >>"$state_dir/polkit.log" 2>&1 &
        break
      fi
    done
  fi

  if [[ "${P3R_SKIP_CLIPHIST:-0}" != "1" ]] && command -v wl-paste >/dev/null 2>&1 && command -v cliphist >/dev/null 2>&1; then
    wl-paste --type text --watch cliphist store >/dev/null 2>&1 &
    wl-paste --type image --watch cliphist store >/dev/null 2>&1 &
  fi

  local hook="${P3R_STARTUP_HOOK:-${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/startup.sh}"
  if [[ -x "$hook" ]]; then
    "$hook" >>"$state_dir/startup.log" 2>&1 &
  fi
}

sleep_scaled() {
  local secs="$1"
  local scale="${P3R_BACKOFF_SCALE:-1}"
  if [[ "$scale" == "1" ]]; then
    sleep "$secs"
  else
    python3 -c "import time, sys; time.sleep(float(sys.argv[1]) * float(sys.argv[2]))" "$secs" "$scale"
  fi
}

run_shell() {
  local qs_bin="${P3R_QUICKSHELL_BIN:-quickshell}"
  command -v "$qs_bin" >/dev/null 2>&1 || return 0

  local shell_dir wp state_dir intel_icd
  shell_dir="$(find_shell_dir)"
  [[ -f "$shell_dir/shell.qml" ]] || return 0
  wp="$(find_wallpaper)"
  state_dir="$(state_log_dir)"
  intel_icd="$(find_intel_icd)"

  local -a env_args=(
    "QT_QPA_PLATFORM=wayland"
    "P3R_WALLPAPER=$wp"
    "P3R_SESSION_BIN=${P3R_SESSION_SELF:-$0}"
  )
  # The bar is dark: Breeze draws its tray icons dark grey, the dark set has them light.
  [[ -n "${QS_ICON_THEME:-}" || ! -d /usr/share/icons/breeze-dark ]] || env_args+=("QS_ICON_THEME=breeze-dark")
  # The title scene stands on the desktop. A picture given to the installer replaces it; the wallpaper Mizu remembers
  # only stands in while the scene is not built. P3R_WALLPAPER_STYLE=picture or living decides by hand.
  local scene="${P3R_TITLE_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop/title}/title.json"
  if [[ -z "${P3R_WALLPAPER_STYLE:-}" && -z "${P3R_WALLPAPER:-}" && -n "$wp" ]] \
    && [[ ! -f "$scene" || "$wp" != "$(current_wallpaper)" ]]; then
    env_args+=("P3R_WALLPAPER_STYLE=picture")
  fi
  local notify="${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop/sounds/notify.wav"
  if [[ -z "${P3R_NOTIFY_SOUND:-}" && -f "$notify" ]]; then
    env_args+=("P3R_NOTIFY_SOUND=$notify")
  fi
  local midnight="${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop/midnight"
  if [[ -z "${P3R_MIDNIGHT_DIR:-}" && -f "$midnight/clock.json" ]]; then
    env_args+=("P3R_MIDNIGHT_DIR=$midnight")
  fi
  local hud="${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop/hud"
  if [[ -z "${P3R_HUD_DIR:-}" && -f "$hud/hud.json" ]]; then
    # Cut before the mail screen existed: half of the bar would be missing. The drawn bar stands in.
    if [[ -f "$hud/mail-chip.png" ]]; then
      env_args+=("P3R_HUD_DIR=$hud")
    else
      echo "p3r-niri-session: the pictures in $hud are from an older version; run scripts/build-hud.py" >&2
    fi
  fi
  local title="${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop/title"
  if [[ -z "${P3R_TITLE_DIR:-}" && -f "$title/title.json" ]]; then
    env_args+=("P3R_TITLE_DIR=$title")
  fi
  local day="${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop/day-change"
  if [[ -z "${P3R_DAY_DIR:-}" && -f "$day/day.json" ]]; then
    env_args+=("P3R_DAY_DIR=$day")
  fi
  local space="${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop/space"
  if [[ -z "${P3R_SPACE_DIR:-}" && -f "$space/space.json" ]]; then
    env_args+=("P3R_SPACE_DIR=$space")
  fi
  local vendors pam_service
  vendors="$(gpu_vendors)"
  # Mesa draws the shell, except where the only card is NVIDIA's.
  if [[ -f "/usr/share/glvnd/egl_vendor.d/50_mesa.json" && "$vendors" != "0x10de" ]]; then
    env_args+=("__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json")
  fi
  if [[ -n "$intel_icd" && "$vendors" == *0x8086* ]]; then
    env_args+=("VK_DRIVER_FILES=$intel_icd")
  fi
  pam_service="$(find_pam_service)"
  if [[ -n "$pam_service" ]]; then
    env_args+=("P3R_PAM_DIR=${pam_service% *}" "P3R_PAM_CONFIG=${pam_service#* }")
  fi

  local backoff=1
  local window_secs=15
  local crash_limit=3
  local -a crash_times=()
  local sock="${XDG_RUNTIME_DIR:-/tmp}/p3r-shell.sock"

  while true; do
    if [[ -S "$sock" ]] && ! send_shell_ipc "ping" 2>/dev/null; then
      rm -f "$sock"
    fi
    local rc=0
    env "${env_args[@]}" "$qs_bin" -p "$shell_dir" >>"$state_dir/shell.log" 2>&1 || rc=$?
    if [[ $rc -eq 0 ]]; then
      start_mako
      return 0
    fi
    local now
    now="$(date +%s)"
    local -a recent=("$now")
    for t in "${crash_times[@]:-}"; do
      [[ -n "$t" ]] || continue
      if (( now - t <= window_secs )); then
        recent+=("$t")
      fi
    done
    crash_times=("${recent[@]}")
    if (( ${#crash_times[@]} >= crash_limit )); then
      echo "p3r-shell: $crash_limit crashes in ${window_secs}s, next try in 30 s (see $state_dir/shell.log)" >&2
      # Without the shell there is no bar and no lock screen: keep trying as long as the compositor lives.
      start_mako
      sleep_scaled 30
      niri msg version >/dev/null 2>&1 || return 1
      if [[ -n "$mako_pid" ]]; then
        kill "$mako_pid" 2>/dev/null || true
        wait "$mako_pid" 2>/dev/null || true
        mako_pid=""
      fi
      crash_times=()
      backoff=1
      continue
    fi
    sleep_scaled "$backoff"
    backoff=$(( backoff < 4 ? backoff * 2 : 4 ))
  done
}

invoke_fallback() {
  local daemon="$1"
  local reason="$2"
  if [[ -n "${P3R_FALLBACK_CMD:-}" ]]; then
    "$P3R_FALLBACK_CMD" --reason "$reason"
    return $?
  fi
  if command -v whiptail >/dev/null 2>&1 && [[ -t 0 && -t 1 ]]; then
    if whiptail --title "P3R Desktop Recovery" --yesno "p3r-daemon failed:\n\n$reason\n\nRetry starting the menu? (No opens a recovery shell or exits)" 14 68; then
      return 10
    fi
  fi
  if [[ -n "${WAYLAND_DISPLAY:-}" ]]; then
    local term=""
    for cand in "${TERMINAL:-}" kitty ghostty alacritty foot wezterm xterm; do
      if [[ -n "$cand" ]] && command -v "${cand%% *}" >/dev/null 2>&1; then
        term="$cand"
        break
      fi
    done
    if [[ -n "$term" ]]; then
      local -a term_cmd=()
      read -r -a term_cmd <<< "$term"
      if [[ "${term_cmd[0]##*/}" == "wezterm" ]]; then
        "${term_cmd[@]}" start -- "$daemon" fallback --reason "$reason"
      else
        "${term_cmd[@]}" -e "$daemon" fallback --reason "$reason"
      fi
      return $?
    fi
  fi
  if [[ -t 0 && -t 1 ]]; then
    "$daemon" fallback --reason "$reason"
    return $?
  fi
  "$daemon" fallback --reason "$reason" --no-tty
  return 0
}

supervise() {
  local daemon state_dir
  daemon="$(find_daemon_bin)"
  state_dir="$(state_log_dir)"
  local backoff=1
  local max_backoff=4
  local window_secs=15
  local crash_limit=3
  local -a crash_times=()

  while true; do
    local log_dir err_file fifo tee_pid
    log_dir="$(mktemp -d)"
    err_file="$log_dir/stderr.log"
    fifo="$log_dir/stderr.fifo"
    mkfifo "$fifo"
    tee -a "$state_dir/daemon.log" "$err_file" <"$fifo" >&2 &
    tee_pid=$!

    local rc=0
    "$daemon" run 2>"$fifo" || rc=$?
    wait "$tee_pid" || true

    local reason
    reason="$(tail -n 5 "$err_file" | tr '\n' ' ' | sed 's/  */ /g; s/[[:space:]]*$//')"
    rm -rf "$log_dir"

    if [[ $rc -eq 0 ]]; then
      return 0
    fi
    [[ -n "$reason" ]] || reason="p3r-daemon exited with code $rc"

    local now
    now="$(date +%s)"
    local -a recent=("$now")
    for t in "${crash_times[@]:-}"; do
      [[ -n "$t" ]] || continue
      if (( now - t <= window_secs )); then
        recent+=("$t")
      fi
    done
    crash_times=("${recent[@]}")

    # Immediate fallback if asset pack is missing/corrupt or crash loop threshold reached.
    if [[ "$reason" == *"asset pack:"* || "$reason" == *"pack asset "* ]] || (( ${#crash_times[@]} >= crash_limit )); then
      local fb_rc=0
      invoke_fallback "$daemon" "$reason" || fb_rc=$?
      if [[ $fb_rc -eq 10 ]]; then
        crash_times=()
        backoff=1
        continue
      fi
      if [[ $fb_rc -eq 11 && -n "${NIRI_SOCKET:-}" ]] && command -v niri >/dev/null 2>&1; then
        niri msg action quit --skip-confirmation || true
      fi
      return 0
    fi

    sleep_scaled "$backoff"
    if (( backoff * 2 <= max_backoff )); then
      backoff=$(( backoff * 2 ))
    else
      backoff=$max_backoff
    fi
  done
}

toggle_menu() {
  local daemon state_dir err="" screen="${1:-}"
  case "$screen" in
    "" | root | skill | item | equip | persona | status | quest | commu | calendar | system | config | audio | display | network | power | input | shortcuts) ;;
    *)
      echo "usage: p3r-niri-session --toggle [root|skill|item|equip|persona|status|quest|commu|calendar|system|config|audio|display|network|power|input|shortcuts]" >&2
      return 64
      ;;
  esac
  daemon="$(find_daemon_bin)"
  state_dir="$(state_log_dir)"
  # Menu, message list and floors all take the whole keyboard: only one may be open. This closes both of the shell's.
  send_shell_ipc "notes-close" || true
  if "$daemon" toggle ${screen:+"$screen"} >/dev/null 2>&1; then
    return 0
  fi
  if [[ -f "$state_dir/daemon.log" ]]; then
    err="$(tail -n 3 "$state_dir/daemon.log" | tr '\n' ' ' | sed 's/  */ /g; s/[[:space:]]*$//')"
  fi
  [[ -n "$err" ]] || err="p3r-daemon is not running (check $state_dir/daemon.log)"
  if command -v notify-send >/dev/null 2>&1; then
    notify-send -u critical "P3R Camp Menu unavailable" "$err" || true
  fi
  echo "p3r-niri-session: $err" >&2
  return 1
}

launch_terminal() {
  local term=""
  use_kitty_dir
  term="$(pick_terminal_cmd)" || {
    echo "p3r-niri-session: no terminal emulator found" >&2
    return 1
  }
  local -a term_cmd=()
  read -r -a term_cmd <<< "$term"
  if [[ $# -gt 0 ]]; then
    if [[ "${term_cmd[0]##*/}" == "wezterm" ]]; then
      exec "${term_cmd[@]}" start -- "$@"
    else
      exec "${term_cmd[@]}" -e "$@"
    fi
  else
    exec "${term_cmd[@]}"
  fi
}

lock_session() {
  if send_shell_ipc "lock"; then
    return 0
  fi
  loginctl lock-session || true
  # logind accepts the request even when nothing listens, so never let it pass for a locked screen.
  if command -v notify-send >/dev/null 2>&1; then
    notify-send -u critical "The screen may not be locked" "The desktop shell does not answer. Lock again in a moment." || true
  fi
  echo "p3r-niri-session: the shell does not answer; the screen may not be locked" >&2
  return 1
}

# How many percent one press of a volume or brightness key goes, from the Config page.
key_step() {
  local n
  n="$(jq -r --arg k "$1" '.[$k]' "${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/settings.json" 2>/dev/null)" || n=
  [[ "$n" =~ ^(1|2|5|10)$ ]] || n=5
  echo "$n"
}

adjust_volume() {
  local op="${1:-}"
  case "$op" in
    up) wpctl set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ "$(key_step volume_step)%+" ;;
    down) wpctl set-volume @DEFAULT_AUDIO_SINK@ "$(key_step volume_step)%-" ;;
    +5%) wpctl set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 5%+ ;;
    -5%) wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%- ;;
    mute) wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle ;;
    mic-mute)
      wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle
      local now state=on
      now="$(wpctl get-volume @DEFAULT_AUDIO_SOURCE@)" # "Volume: 0.87 [MUTED]"
      [[ "$now" != *MUTED* ]] || state=off
      send_shell_ipc "osd-mic $state $(awk '{ printf "%d", $2 * 100 + 0.5 }' <<<"$now")" || true
      return 0
      ;;
    *)
      echo "usage: p3r-niri-session --vol [up | down | +5% | -5% | mute | mic-mute]" >&2
      return 2
      ;;
  esac
  send_shell_ipc "osd-vol" || true
}

# Opens a plugged-in drive in the file manager, or makes it safe to pull out. 3: another part of it is still in use.
drive() {
  local what="$1" dev="$2" at disk
  [[ "$dev" =~ ^/dev/[a-z0-9]+$ && -b "$dev" || -n "${P3R_FAKE_DRIVE:-}" ]] || { echo "p3r-niri-session: no such drive: $dev" >&2; return 2; }
  case "$what" in
    open)
      at="$(lsblk -nro MOUNTPOINT "$dev" | head -n1)"
      if [[ -z "$at" ]]; then
        udisksctl mount -b "$dev" >/dev/null || return 1
        at="$(lsblk -nro MOUNTPOINT "$dev" | head -n1)"
      fi
      [[ -n "$at" ]] || return 1
      # lsblk writes a space as \x20.
      at="$(printf '%b' "$at")"
      setsid -f xdg-open "$at" >/dev/null 2>&1
      ;;
    eject)
      if [[ -n "$(lsblk -nro MOUNTPOINT "$dev")" ]]; then
        udisksctl unmount -b "$dev" >/dev/null || return 1
      fi
      disk="$(lsblk -nro PKNAME "$dev" | head -n1)"
      disk="/dev/${disk:-${dev#/dev/}}"
      [[ -z "$(lsblk -nro MOUNTPOINT "$disk" | tr -d '[:space:]')" ]] || return 3
      # A card reader cannot be switched off; unmounted is enough.
      udisksctl power-off -b "$disk" >/dev/null 2>&1 || true
      ;;
    *)
      echo "usage: p3r-niri-session --drive [open | eject] DEVICE" >&2
      return 2
      ;;
  esac
}

RECORDING="${XDG_RUNTIME_DIR:-/tmp}/p3r-recording" # process, when it began, the film

tell_record() {
  send_shell_ipc "record $*" || case "$1" in
    saved | cut) tell_owner "The recording is saved" "$4" ;;
    failed) tell_owner "The recording did not start" "$2" ;;
  esac
}

# The process of the recording under way. Its number may since belong to another program.
recorder_pid() {
  local pid=""
  [[ -r "$RECORDING" ]] && IFS= read -r pid < "$RECORDING" || return 1
  [[ "$pid" =~ ^[0-9]+$ && "$(cat "/proc/$pid/comm" 2>/dev/null)" == wf-recorder ]] || return 1
  echo "$pid"
}

record() {
  local pid
  case "$1" in
    "")
      if pid="$(recorder_pid)"; then
        stop_recording "$pid"
      elif ! command -v wf-recorder >/dev/null 2>&1; then
        tell_record failed missing
      else
        setsid -f "$0" --record run </dev/null >/dev/null 2>&1
      fi
      ;;
    status) [[ -z "$(recorder_pid)" ]] || sed -n 2p "$RECORDING" ;;
    run) run_recording ;;
    *)
      echo "usage: p3r-niri-session --record [status]" >&2
      return 2
      ;;
  esac
}

stop_recording() {
  local pid="$1" i
  touch "$RECORDING.stop"
  send_shell_ipc "record stopping" || true
  # niri hands a picture to the recorder only when something has changed, and the recorder hears the signal only when one
  # comes. RecordBeat.qml sees to it that they do; one more, now, gives the film its length.
  sleep 0.6
  kill -TERM "$pid" 2>/dev/null || return 0
  for i in $(seq 20); do
    sleep 0.5
    [[ "$(recorder_pid)" == "$pid" ]] || return 0
  done
  kill -KILL "$pid" 2>/dev/null || true # a Matroska file is good up to there
}

# Without its screen or without niri the recorder would write the last picture for ever; and a full disk stops everything.
watch_recording() {
  local pid="$1" output="$2" folder="$3" screens
  while sleep "${P3R_RECORD_LOOK:-3}"; do
    screens="$(niri msg --json outputs 2>/dev/null || true)"
    [[ "$screens" == *"\"$output\""* ]] && (( $(free_mb "$folder") > 500 )) && continue
    kill -KILL "$pid" 2>/dev/null || true
    return 0
  done
}

free_mb() { df -Pm "$1" | awk 'NR == 2 { print $4 }'; }

run_recording() {
  local output folder file sink sources help sound=silent pid watcher begun took how=cut code=0
  local -a hear=()
  # Two presses close together: only one of them records.
  exec 9> "$RECORDING.lock"
  flock -n 9 || return 0
  rm -f "$RECORDING" "$RECORDING.stop"
  output="$(niri msg --json focused-output | python3 -c 'import json, sys; print(json.load(sys.stdin)["name"])')" \
    || { tell_record failed start; return 1; }
  folder="$(xdg-user-dir VIDEOS 2>/dev/null || true)"
  [[ -n "$folder" && "${folder%/}" != "$HOME" ]] || folder="$HOME/Videos"
  mkdir -p "$folder"
  (( $(free_mb "$folder") > 1000 )) || { tell_record failed full; return 1; }
  file="$folder/P3R-$(date +%Y-%m-%d_%H-%M-%S).mkv"
  # What the speakers play. Left to itself the recorder may take the microphone. The lists are read whole: `grep -q` at
  # the end of a pipe stops its writer early, which pipefail takes for "not found".
  sink="$(pactl get-default-sink 2>/dev/null || true)"
  sources="$(pactl list short sources 2>/dev/null || true)"
  if [[ -n "$sink" && "$sources" == *$'\t'"$sink.monitor"$'\t'* ]]; then
    sound=sound
    hear=("--audio=$sink.monitor")
    help="$(wf-recorder --help 2>&1 || true)"
    [[ "$help" != *--audio-backend* ]] || hear+=(--audio-backend=pulse)
  fi
  # At most about 60 pictures a second (72 of 144). Not `-r 60`: that repeats the last picture for all the time a screen
  # stood still, thousands at once, and the end of the film is late or lost.
  # The recorder labels every film as full range, whatever is in it: without `scale` black is grey and all is pale.
  wf-recorder -o "$output" -f "$file" -c libx264 -p preset=veryfast -p crf=20 -x yuv420p \
    -F "select='isnan(prev_selected_t)+gte(t-prev_selected_t,0.0125)',scale=out_range=pc:out_color_matrix=bt709,format=yuv420p" \
    -p colorspace=bt709 -p color_primaries=bt709 -p color_trc=bt709 "${hear[@]}" \
    </dev/null >"$RECORDING.log" 2>&1 9>&- &
  pid=$!
  begun="$(date +%s)"
  printf '%s\n' "$pid" "$begun" "$file" > "$RECORDING"
  send_shell_ipc "record on $begun" || true
  watch_recording "$pid" "$output" "$folder" 9>&- &
  watcher=$!
  wait "$pid" || code=$?
  kill "$watcher" 2>/dev/null || true
  took=$(( $(date +%s) - begun ))
  [[ ! -e "$RECORDING.stop" ]] || how=saved
  rm -f "$RECORDING" "$RECORDING.stop"
  if [[ ! -s "$file" || ( "$how" == cut && "$code" != 0 && "$took" -lt 1 ) ]]; then
    rm -f "$file"
    tell_record failed start
    return 1
  fi
  tell_record "$how" "$took" "$sound" "$file"
}

adjust_brightness() {
  local op="${1:-}"
  case "$op" in
    up) op="+$(key_step bright_step)%" ;;
    down) op="-$(key_step bright_step)%" ;;
    +5% | -5%) ;;
    *)
      echo "usage: p3r-niri-session --bright [up | down | +5% | -5%]" >&2
      return 2
      ;;
  esac
  # All screens, each by the same share. It says the number at once and goes on talking to the monitors.
  local pct=""
  "$(find_daemon_bin)" bright "$op" 2>/dev/null | {
    if IFS= read -r pct && [[ "$pct" =~ ^[0-9]+$ ]]; then
      send_shell_ipc "osd-bright $pct" || true
      cat >/dev/null
    else
      exit 1
    fi
  } && return 0
  # No daemon, or one that does not know how: the laptop's own screen.
  brightnessctl set "${op:1}${op:0:1}" >/dev/null
  send_shell_ipc "osd-bright" || true
}

# Input methods of the current fcitx5 group, in the order of the owner's profile. Only read: Plasma shares the file.
ime_items() {
  awk '
    /^\[Groups\/[0-9]+\]$/ { part = "group"; g = $0; gsub(/[^0-9]/, "", g); next }
    /^\[Groups\/[0-9]+\/Items\/[0-9]+\]$/ { part = "item"; g = $0; sub(/^\[Groups\//, "", g); sub(/\/.*/, "", g); next }
    /^\[/ { part = ""; next }
    part == "group" && /^Name=/ { if (substr($0, 6) == want || first == "") pick = g; first = "seen" }
    part == "item" && /^Name=/ { items[g] = items[g] substr($0, 6) "\n" }
    END { printf "%s", items[pick] }
  ' want="$1" "${XDG_CONFIG_HOME:-$HOME/.config}/fcitx5/profile" 2>/dev/null || true
}

switch_ime() {
  local to="${1:-next}" now group pattern="" pick="" i
  case "$to" in
    next) ;;
    en) pattern='^keyboard-' ;;
    vi) pattern='^(lotus|unikey|bamboo)' ;;
    ja) pattern='^(anthy|mozc|kkc|skk)' ;;
    *)
      echo "usage: p3r-niri-session --ime [next|en|vi|ja]" >&2
      return 2
      ;;
  esac
  now="$(fcitx5-remote -n 2>/dev/null || true)"
  group="$(fcitx5-remote -q 2>/dev/null || true)"
  local -a items=()
  mapfile -t items < <(ime_items "$group")
  if [[ "$to" == next ]]; then
    for i in "${!items[@]}"; do
      [[ "${items[$i]}" == "$now" ]] && pick="${items[$(( (i + 1) % ${#items[@]} ))]}"
    done
    [[ -n "$pick" ]] || pick="${items[0]:-}"
  else
    for i in "${items[@]}"; do
      if [[ "$i" =~ $pattern ]]; then pick="$i"; break; fi
    done
  fi
  if [[ -z "$now" || -z "$pick" ]] || ! fcitx5-remote -s "$pick"; then
    tell_owner "The typing language did not change" "fcitx5 is not running, or this language is not in its list."
    return 1
  fi
  send_shell_ipc "osd-ime" || true
}

tell_owner() {
  if command -v notify-send >/dev/null 2>&1; then
    notify-send -a "P3R Desktop" "$1" "$2" || true
  fi
  echo "p3r-niri-session: $1. $2" >&2
}

# Fills `laptop` (empty on a desktop PC) and `others`, the connected screens beside it, switched off or not.
read_screens() {
  local name
  laptop=""
  others=()
  while IFS= read -r name; do
    [[ -n "$name" ]] || continue
    if [[ "$name" =~ ^(eDP|LVDS|DSI) ]]; then laptop="$name"; else others+=("$name"); fi
  done < <(niri msg --json outputs | jq -r 'keys[]')
}

# Places the given screens side by side from x = $1 on, their tops level.
line_up() {
  local x="$1" name
  shift
  for name in "$@"; do
    niri msg output "$name" on
    niri msg output "$name" position set "$x" 0
    x=$(( x + $(niri msg --json outputs | jq -r --arg n "$name" '.[$n].logical.width // 1920') ))
  done
}

# Super+P. niri forgets these changes at logout, so every session starts extended.
display_mode() {
  local mode="${1:-menu}" laptop="" first name state="${XDG_RUNTIME_DIR:-/tmp}/p3r-display-mode"
  local -a others=()
  case "$mode" in
    menu)
      send_shell_ipc "display $(cat "$state" 2>/dev/null || echo extend)"
      return
      ;;
    extend | mirror | pc | second) ;;
    *)
      echo "usage: p3r-niri-session --display [menu|extend|mirror|pc|second]" >&2
      return 2
      ;;
  esac
  read_screens
  first="${others[0]:-}"
  if [[ -z "$first" && ( "$mode" == mirror || "$mode" == second ) ]]; then
    tell_owner "No other screen is connected" "Plug one in, then press Super+P again."
    return 1
  fi
  pkill -x wl-mirror 2>/dev/null || true
  case "$mode" in
    extend | mirror) line_up 0 ${laptop:+"$laptop"} "${others[@]}" ;;
    pc)
      [[ -n "$laptop" ]] || return 1
      line_up 0 "$laptop"
      for name in "${others[@]}"; do niri msg output "$name" off; done
      ;;
    second)
      line_up 0 "${others[@]}"
      [[ -z "$laptop" ]] || niri msg output "$laptop" off
      ;;
  esac
  # niri cannot show one picture twice; wl-mirror draws the laptop's on the other screen.
  if [[ "$mode" == mirror && -n "$laptop" ]]; then
    setsid -f wl-mirror --fullscreen-output "$first" "$laptop" >/dev/null 2>&1
  fi
  echo "$mode" > "$state"
  if [[ "$mode" != extend && "${P3R_DISPLAY_WATCH:-1}" == 1 ]]; then
    setsid -f "$0" --display-watch "$mode" "${others[@]}" >/dev/null 2>&1
  fi
}

# Pulling the cable ends every mode but the usual one: the laptop must light up again, and the screen, once it is
# back, must not stay switched off.
watch_display() {
  local mode="$1" laptop="" name state="${XDG_RUNTIME_DIR:-/tmp}/p3r-display-mode"
  local -a others=()
  shift
  while sleep 2 && [[ "$(cat "$state" 2>/dev/null)" == "$mode" ]]; do
    niri msg version >/dev/null 2>&1 || return 0
    read_screens
    (( ${#others[@]} == 0 )) || continue
    for name in "$@" $laptop; do niri msg output "$name" on || true; done
    pkill -x wl-mirror 2>/dev/null || true
    echo extend > "$state"
    return 0
  done
}

launch_niri() {
  local cfg="$1"
  local niri_bin="${P3R_NIRI_BIN:-niri}"
  if [[ -z "${WAYLAND_DISPLAY:-}" && "${P3R_NO_SESSION_FLAG:-0}" != "1" && -z "${P3R_NIRI_BIN:-}" ]]; then
    # Go through niri-session so niri.service starts graphical-session.target (portals need it). niri.service runs
    # plain `niri --session`, which reads its config from NIRI_CONFIG; niri-session imports this environment.
    if command -v niri-session >/dev/null 2>&1; then
      export NIRI_CONFIG="$cfg"
      exec niri-session
    fi
    exec "$niri_bin" --session -c "$cfg"
  else
    exec "$niri_bin" -c "$cfg"
  fi
}

case "${1:-}" in
  --startup-init)
    # Screens are extended at every login.
    rm -f "${XDG_RUNTIME_DIR:-/tmp}/p3r-display-mode"
    startup_init
    ;;
  --shell)
    run_shell
    ;;
  --supervise)
    supervise
    ;;
  --toggle)
    toggle_menu "${2:-}"
    ;;
  --terminal)
    shift
    launch_terminal "$@"
    ;;
  --notes)
    "$(find_daemon_bin)" hide >/dev/null 2>&1 || true
    send_shell_ipc "notes"
    ;;
  --space)
    "$(find_daemon_bin)" hide >/dev/null 2>&1 || true
    # The shell itself opens the overview when it has no pictures for the floors.
    send_shell_ipc "space" || niri msg action toggle-overview
    ;;
  --midnight)
    send_shell_ipc "midnight"
    ;;
  --day-change)
    send_shell_ipc "day-change"
    ;;
  --quiet)
    send_shell_ipc "quiet"
    ;;
  --lock)
    lock_session
    ;;
  --vol)
    adjust_volume "${2:-}"
    ;;
  --drive)
    drive "${2:-}" "${3:-}"
    ;;
  --record)
    record "${2:-}"
    ;;
  --media)
    case "${2:-}" in
      toggle | next | previous) send_shell_ipc "media $2" ;;
      *)
        echo "usage: p3r-niri-session --media [toggle | next | previous]" >&2
        exit 2
        ;;
    esac
    ;;
  --ime)
    switch_ime "${2:-next}"
    ;;
  --display)
    [[ "${2:-menu}" != menu ]] || "$(find_daemon_bin)" hide >/dev/null 2>&1 || true
    display_mode "${2:-menu}"
    ;;
  --display-watch)
    shift
    watch_display "$@"
    ;;
  --bright)
    adjust_brightness "${2:-}"
    ;;
  "")
    cfg="$(find_niri_config)"
    export_session_env
    launch_niri "$cfg"
    ;;
  *)
    echo "usage: p3r-niri-session [--startup-init | --shell | --supervise | --toggle | --terminal [CMD...] | --notes | --space | --midnight | --day-change | --quiet | --lock | --vol +5%|-5%|mute|mic-mute | --media toggle|next|previous | --record [status] | --drive open|eject DEVICE | --bright +5%|-5% | --ime next|en|vi|ja | --display menu|extend|mirror|pc|second]" >&2
    exit 2
    ;;
esac
