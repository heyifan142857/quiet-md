%global debug_package %{nil}
%global app_id io.github.heyifan142857.Inkfold
Name:           inkfold
Version:        %{inkfold_version}
Release:        1%{?dist}
Summary:        Offline Markdown notebook with native Vim editing
License:        MIT
ExclusiveArch:  x86_64
Source0:        inkfold
Source1:        %{app_id}.desktop
Source2:        %{app_id}.svg
Source3:        LICENSE
Source4:        THIRD_PARTY.md
Source5:        README.zh-CN.md
Source6:        VIM.md
Requires:       vulkan-loader
Requires:       libxkbcommon-x11
Requires:       libwayland-client
Requires:       xdg-utils
Requires:       xdg-desktop-portal

%description
Inkfold edits local Markdown notes with a native Rust block editor, Vim
motions, search, links, tables, equations and file history.

%install
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/inkfold
install -Dm644 %{SOURCE1} %{buildroot}%{_datadir}/applications/%{app_id}.desktop
install -Dm644 %{SOURCE2} %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
install -Dm644 %{SOURCE3} %{buildroot}%{_licensedir}/inkfold/LICENSE
install -Dm644 %{SOURCE4} %{buildroot}%{_licensedir}/inkfold/THIRD_PARTY.md

install -Dm644 %{SOURCE5} %{buildroot}%{_docdir}/inkfold/README.zh-CN.md
install -Dm644 %{SOURCE6} %{buildroot}%{_docdir}/inkfold/VIM.md

%check
%{buildroot}%{_bindir}/inkfold --version | grep -Fx 'Inkfold %{version}'
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop

%files
%{_bindir}/inkfold
%{_datadir}/applications/%{app_id}.desktop
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
%license %{_licensedir}/inkfold
%doc %{_docdir}/inkfold
