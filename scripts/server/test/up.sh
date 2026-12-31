#!/bin/sh
# Starts the test server on 127.0.0.1 with a key made for it, installs antrod, and prints how
# to reach it. Your own ~/.ssh is not touched.   Stop it with: docker rm -f antro-test-server
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
work=${1:-$(mktemp -d /tmp/antro-server.XXXXXX)}
port=${ANTRO_TEST_PORT:-2222}

docker build -q -t antro-test-server "$dir" >/dev/null
docker rm -f antro-test-server >/dev/null 2>&1 || true
docker run -d --name antro-test-server -p "127.0.0.1:$port:22" antro-test-server >/dev/null

[ -f "$work/key" ] || ssh-keygen -q -t ed25519 -N '' -f "$work/key"
docker exec -i antro-test-server sh -c \
    'install -d -m 700 -o dev -g dev /home/dev/.ssh && cat > /home/dev/.ssh/authorized_keys && chown dev:dev /home/dev/.ssh/authorized_keys' \
    < "$work/key.pub"
host_key=$(docker exec antro-test-server cat /etc/ssh/ssh_host_ed25519_key.pub)
echo "[127.0.0.1]:$port $host_key" > "$work/known_hosts"
cat > "$work/config" <<CONF
Host antro-test
    HostName 127.0.0.1
    Port $port
    User dev
    IdentityFile $work/key
    IdentitiesOnly yes
    UserKnownHostsFile $work/known_hosts
CONF

# The install script uses plain ssh and scp; point them at this configuration only.
mkdir -p "$work/bin"
for tool in ssh scp; do
    printf '#!/bin/sh\nexec /usr/bin/%s -F "%s/config" "$@"\n' "$tool" "$work" > "$work/bin/$tool"
    chmod +x "$work/bin/$tool"
done
sleep 1
PATH="$work/bin:$PATH" "$dir/../install.sh" antro-test >&2
echo "$work"
