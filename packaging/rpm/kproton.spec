# Local/COPR build spec. Fetches crates at build time (network required);
# a Fedora-guideline package would vendor crates and use %cargo_* macros.
Name:           kproton
Version:        0.1.0
Release:        1%{?dist}
Summary:        Linux gaming compatibility platform (diagnostics, runtimes, anti-cheat status)
License:        GPL-3.0-or-later
URL:            https://github.com/Ubuunntuu/KProton
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo rust gcc gcc-c++ cmake
BuildRequires:  qt6-qtbase-devel qt6-qtdeclarative-devel
Requires:       qt6-qtdeclarative
Recommends:     steam wine

%description
KProton detects Wine/Proton runtimes and Steam games, manages per-game
profiles, reports anti-cheat status with evidence, analyses Windows drivers
statically, and keeps a local compatibility database. It never bypasses
anti-cheat or modifies kernel security settings.

%prep
%autosetup

%build
cargo build --release --locked
cmake -S desktop -B desktop/build -DCMAKE_BUILD_TYPE=RelWithDebInfo -DCMAKE_SKIP_RPATH=ON
cmake --build desktop/build %{?_smp_mflags}

%check
cargo test --release --locked

%install
install -Dm755 target/release/kprotond %{buildroot}%{_bindir}/kprotond
install -Dm755 target/release/kproton %{buildroot}%{_bindir}/kproton
install -Dm755 desktop/build/kproton-control-center %{buildroot}%{_bindir}/kproton-control-center
install -Dm644 packaging/desktop/io.github.kproton.ControlCenter.desktop %{buildroot}%{_datadir}/applications/io.github.kproton.ControlCenter.desktop
sed 's|%%h/.local/bin/kprotond|%{_bindir}/kprotond|' packaging/systemd/kprotond.service > kprotond.service
install -Dm644 kprotond.service %{buildroot}%{_userunitdir}/kprotond.service

%files
%license LICENSE
%doc README.md SECURITY.md documentation/
%{_bindir}/kprotond
%{_bindir}/kproton
%{_bindir}/kproton-control-center
%{_datadir}/applications/io.github.kproton.ControlCenter.desktop
%{_userunitdir}/kprotond.service

%changelog
* Sat Dec 12 2026 KProton contributors - 0.1.0-1
- Initial package
