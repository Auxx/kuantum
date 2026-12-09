# Plasma's Wayland protocols

`kde-output-device-v2.xml` and `kde-output-management-v2.xml`, unchanged,
from **plasma-wayland-protocols 1.23.0** (Fedora's
`plasma-wayland-protocols-1.23.0-1.fc45`, the release Plasma 6.8.4 is built
against), copied 2026-12-09 (technical checks § 1). They define
`kde_output_device_registry_v2` up to v26 and `kde_output_management_v2` up
to v22; the service binds each at the lower of that and what the compositor
offers (NF-5.2). Upgrading means copying a newer release here and raising the
maximum versions in `src/plasma/wayland.rs`.
