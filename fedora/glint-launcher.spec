# Packages a program that rpm.sh has already built, so there is nothing to compile here.
%global debug_package %{nil}
%global source_date_epoch_from_changelog 0
%global __strip /bin/true
Name:           glint-launcher
Version:        %{glint_version}
Release:        %{glint_release}%{?dist}
Summary:        A small, fast Minecraft launcher
License:        MIT AND OFL-1.1
ExclusiveArch:  x86_64
Requires:       hicolor-icon-theme, fontconfig, glib2, xdg-utils, libxkbcommon, libxkbcommon-x11
Recommends:     pipewire-utils
Requires:       libglvnd-egl, libglvnd-glx, libwayland-client, libwayland-egl, libwayland-cursor, libX11, libXcursor, libXi, libXrandr
Recommends:     libsecret, xdg-desktop-portal, xrandr

%description
Installs and starts Minecraft: Java Edition with Fabric, NeoForge or no mod
loader, and gets mods and modpacks from Modrinth.

%install
install -Dpm755 %{glint_files}/glint %{buildroot}%{_bindir}/glint
install -Dpm644 %{glint_files}/app.glint.launcher.desktop %{buildroot}%{_datadir}/applications/app.glint.launcher.desktop
install -Dpm644 %{glint_files}/app.glint.launcher.metainfo.xml %{buildroot}%{_metainfodir}/app.glint.launcher.metainfo.xml
install -Dpm644 %{glint_files}/glint.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/app.glint.launcher.png
install -Dpm644 %{glint_files}/Inter-LICENSE.txt %{buildroot}%{_licensedir}/%{name}/Inter-LICENSE.txt

%files
%license %{_licensedir}/%{name}/Inter-LICENSE.txt
%{_bindir}/glint
%{_datadir}/applications/app.glint.launcher.desktop
%{_metainfodir}/app.glint.launcher.metainfo.xml
%{_datadir}/icons/hicolor/256x256/apps/app.glint.launcher.png
