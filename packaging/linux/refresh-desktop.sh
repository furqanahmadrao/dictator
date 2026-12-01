#!/bin/sh
# Post-install / post-remove hook for the Dictator .deb package so desktop
# environments pick up the launcher entry and hicolor icons immediately.
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
exit 0
