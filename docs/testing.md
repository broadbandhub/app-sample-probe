# Proving an app on gateway firmware

A unit test shows the code is right. It does not show that a gateway
will install the image, give it a network, or let its packets out. This
procedure does, on real gateway firmware in a container, with no
gateway and no ACS.

It uses the prplOS harness from
[cpe-labs](https://github.com/ispx-limited/cpe-labs), which boots the
prpl Foundation's firmware under QEMU. It needs Docker and, for
reasonable speed, `/dev/kvm`. Build the harness image first, from a
checkout of cpe-labs: `docker build -t prplos-harness harness/prplos/`.

## Set up

A network, a registry the gateway can pull from, a receiver that prints
what it is sent, and a gateway:

```bash
docker network create lab

mkdir certs
openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj "/CN=registry.lab" \
  -addext "subjectAltName=DNS:registry.lab" -keyout certs/key.pem -out certs/cert.pem
docker run -d --name registry --network lab --network-alias registry.lab \
  -v "$PWD/certs:/certs:ro" -e REGISTRY_HTTP_ADDR=0.0.0.0:443 \
  -e REGISTRY_HTTP_TLS_CERTIFICATE=/certs/cert.pem -e REGISTRY_HTTP_TLS_KEY=/certs/key.pem \
  registry:2

docker run -d --name collector --network lab python:3.12-alpine python -c '
import http.server
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        print(self.rfile.read(int(self.headers["Content-Length"])).decode(), flush=True)
        self.send_response(204); self.end_headers()
    def log_message(self, *a): pass
http.server.ThreadingHTTPServer(("0.0.0.0", 80), H).serve_forever()'

docker run -d --name gateway --network lab --device /dev/kvm \
  -e REGISTRY_INSECURE=1 prplos-harness
```

The gateway's resolver does not answer for names on the lab network, so
give the app the collector's address:

```bash
COLLECTOR=$(docker inspect collector --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}')
```

## Install

Build for the gateway's architecture and push:

```bash
docker build --platform linux/amd64 -t app:test .
docker run --rm --network lab -v /var/run/docker.sock:/var/run/docker.sock \
  quay.io/skopeo/stable copy --dest-tls-verify=false \
  docker-daemon:app:test docker://registry.lab/app:test
```

Wait for the execution environment, then install. If it has not come
up two minutes after a first boot, reboot the gateway
(`docker exec gateway prplctl run reboot`) and wait again:

```bash
until docker exec gateway prplctl run "ubus-cli 'SoftwareModules.ExecEnv.1.Status?'" | grep -q '"Up"'; do sleep 10; done

UUID=$(python3 -c "import uuid; print(uuid.uuid5(uuid.NAMESPACE_DNS, 'app.example'))")
docker exec gateway prplctl run "ubus-cli \"SoftwareModules.InstallDU(URL='docker://registry.lab/app:test', UUID='$UUID', ExecutionEnvRef='generic', NetworkConfig={AccessInterfaces=[{Reference='Lan'},{Reference='Wan'}]}, EnvVariable=[{Key='APP_INTERVAL_SECONDS',Value='30'},{Key='APP_COLLECTOR_URL',Value='http://$COLLECTOR/reports'}])\""
```

## What to check, and where

| Behaviour | Where to look |
|---|---|
| It installed and started | `ubus-cli 'SoftwareModules.ExecutionUnit.*.Status?'` reads `Active` |
| It is doing its job | `docker logs collector`: a line an interval |
| What it costs | `ubus-cli 'SoftwareModules.ExecutionUnit.*.MemoryInUse?'` |
| It survives a reboot | `prplctl run reboot`, then reports resume with nothing done by hand |
| It stops when removed | `ubus-cli 'SoftwareModules.DeploymentUnit.1.Uninstall()'`, then no line for two intervals |

The first row is the weakest evidence and the second the strongest.
Record the firmware build with the result:
`docker exec gateway prplctl run "cat /etc/openwrt_release"`.

Reboot from inside the firmware as above, not with `docker restart`.

## What this does not show

The harness is x86-64 and emulated. It says nothing about ARM, about a
vendor's firmware, or about memory on real hardware. A result from it
is a result for this firmware build in emulation.
