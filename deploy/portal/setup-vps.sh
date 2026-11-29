#!/usr/bin/env bash
set -euo pipefail

if [[ ${EUID} -ne 0 || $# -ne 1 ]]; then
    printf 'Usage: run as root: %s /path/to/dev-pc-public-key.pub\n' "$0" >&2
    exit 1
fi

. /etc/os-release
if [[ "$ID" != ubuntu || "$VERSION_ID" != 24.04 ]]; then
    printf 'This setup expects Ubuntu 24.04.\n' >&2
    exit 1
fi

ssh-keygen -lf "$1" >/dev/null
public_key=$(cat "$1")
if [[ "$public_key" == *$'\n'* ]]; then
    printf 'Provide one SSH public key.\n' >&2
    exit 1
fi

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y ca-certificates curl ufw unattended-upgrades

install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
chmod 0644 /etc/apt/keyrings/docker.asc
cat > /etc/apt/sources.list.d/docker.sources <<EOF
Types: deb
URIs: https://download.docker.com/linux/ubuntu
Suites: ${UBUNTU_CODENAME:-$VERSION_CODENAME}
Components: stable
Architectures: $(dpkg --print-architecture)
Signed-By: /etc/apt/keyrings/docker.asc
EOF

apt-get update
apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
systemctl enable --now docker

if ! id kemxtri >/dev/null 2>&1; then
    useradd --create-home --shell /bin/bash --user-group kemxtri
fi
usermod -aG docker kemxtri
shop_home=$(getent passwd kemxtri | cut -d: -f6)
install -d -m 0700 -o kemxtri -g kemxtri "$shop_home/.ssh"
authorized="$shop_home/.ssh/authorized_keys"
touch "$authorized"
chown kemxtri:kemxtri "$authorized"
chmod 0600 "$authorized"
if ! grep -Fqx -- "$public_key" "$authorized"; then
    printf '%s\n' "$public_key" >> "$authorized"
fi
install -d -o kemxtri -g kemxtri -m 0750 /opt/kemxtri /opt/kemxtri/src /opt/kemxtri/deploy

cat > /etc/ssh/sshd_config.d/00-kemxtri.conf <<'EOF'
PubkeyAuthentication yes
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
EOF
sshd -t
effective=$(sshd -T)
grep -qx 'passwordauthentication no' <<< "$effective"
grep -qx 'kbdinteractiveauthentication no' <<< "$effective"
grep -qx 'permitrootlogin no' <<< "$effective"
systemctl reload ssh

ufw default deny incoming
ufw default allow outgoing
ufw allow 22/tcp
ufw allow 80/tcp
ufw allow 443/tcp
ufw --force enable

cat > /etc/apt/apt.conf.d/20auto-upgrades <<'EOF'
APT::Periodic::Update-Package-Lists "1";
APT::Periodic::Unattended-Upgrade "1";
EOF
systemctl enable --now unattended-upgrades apt-daily.timer apt-daily-upgrade.timer
