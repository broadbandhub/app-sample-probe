# app-sample-probe

A sample app from [cpecontainers](https://github.com/cpecontainers): a DNS
and reachability probe for broadband gateways. Every interval it
times one DNS lookup and one round trip to the address the lookup
returned, and every window it reports the totals: to stdout, and to a
collector over HTTP when one is set.

It answers one question from where the subscriber's traffic starts: can
this gateway resolve a name and reach a host, and how long does each
take. It is built from the
[cpecontainers app template](https://github.com/cpecontainers/app-template).

## Footprint

| | |
|---|---|
| Binary, armv7 | 383 KB |
| Binary, aarch64 | 369 KB |
| Binary, x86_64 and the image | 400 KB |
| Resident memory, running on prplOS 5.2.1 | 360 KB |
| Processes and threads | 1 |
| Writes to storage | none |

CI fails a binary over 1 MB.

## Settings

Environment variables, set at install.

| Variable | Sets | Default |
|---|---|---|
| `PROBE_HOST` | Name or address to measure | `example.com` |
| `PROBE_IP_VERSION` | `4` or `6`: the family a name is looked up in. An address says its own | 4 |
| `PROBE_PORT` | Port for the TCP round trip | 443 |
| `PROBE_INTERVAL_SECONDS` | Time between samples | 5 |
| `PROBE_WINDOW_SECONDS` | Length of a window | 60 |
| `PROBE_RESOLVER` | Resolver address | first `nameserver` in `/etc/resolv.conf`, or else the default gateway |
| `PROBE_COLLECTOR_URL` | `http://` URL each window is posted to. A `user:password@` in it is sent as HTTP Basic | none |

Point `PROBE_HOST` at something the ISP runs. A fleet of gateways
probing a public host every five seconds is a load on someone else.

## Output

One line a window. This one came from a prplOS gateway:

```json
{"app":"probe","version":"0.1.1","time":1796939017,"host":"example.com","ip_version":4,"resolver":"192.168.3.1","resolver_source":"resolv.conf","dns":{"sent":6,"received":6,"min_us":134,"mean_us":321,"max_us":1183},"dns_error":null,"reach":{"sent":6,"received":6,"min_us":11895,"mean_us":184941,"max_us":1047128},"reach_method":"tcp"}
```

Round trips are in microseconds. A probe that got no answer reports
`null`, never zero. `reach_method` is `icmp` where the container may
open a ping socket and `tcp` where it may not, which on most gateways
is the case; a TCP round trip is a connect, so it includes the host's
accept.

## Install

Through the gateway's software module management: USP `InstallDU()` or
TR-069 `ChangeDUState`, with the image by reference. On prplOS:

```
Device.SoftwareModules.InstallDU(
  URL="docker://ghcr.io/cpecontainers/app-sample-probe:<version>-amd64",
  UUID="<a version 5 UUID>",
  ExecutionEnvRef="generic",
  NetworkConfig={AccessInterfaces=[{Reference="Lan"},{Reference="Wan"}]},
  EnvVariable=[{Key="PROBE_HOST",Value="<host>"},
               {Key="PROBE_COLLECTOR_URL",Value="http://<user>:<password>@<collector>/reports"}])
```

The tag names the gateway's architecture. A release's plain tag,
`<version>`, is a multi-architecture image, which prplOS 5.2.1 cannot
pull; `<version>-amd64`, `<version>-arm64` and `<version>-armv7` each
name one architecture's image by itself.

What a gateway gives an app, and the installs that fail without saying
so, are in the template's
[gateway notes](https://github.com/cpecontainers/app-template/blob/main/docs/gateways.md).

## Where it has run

`compatibility.yaml` holds the same results as records, which the
cpecontainers catalogue reads. Each row is one firmware build, emulated in a
[cpe-labs](https://github.com/ispx-limited/cpe-labs) harness, and says
what was seen at a receiver outside the gateway.

| Firmware build | Installs as | Result |
|---|---|---|
| prplOS 5.2.1 `r0+32319-24d86c7a82`, x86-64 | The image by its `-amd64` tag, by `InstallDU()` | DNS 6 of 6 and TCP 6 of 6 a window. Back by itself 55 seconds after a reboot. No report after `Uninstall()`. No ICMP: the container may not open a ping socket. Needs `NetworkConfig` with `Lan` and `Wan`. |
| OpenWrt 24.10.8 `r29233-443ec4032a` with the iopsys TR-181 stack (swmodd, crun), x86-64 | The image, by `InstallDU()`, pulled from `ghcr.io` | DNS 6 of 6 and TCP 6 of 6 a window. Back by itself after a reboot. No report after `Uninstall()`. No ICMP. Two things to know, below. |
| RDK-B 2026Q1 reference image (dsm, Dobby), arm64 | An OCI bundle tar around the arm64 binary, fetched over HTTP | DNS 6 of 6 and ICMP 6 of 6 a window: the bundle shares the gateway's network and may open a ping socket. No report after `Uninstall()`. **Did not start after a reboot**: the execution unit stayed `Idle` until it was set `Active`. |

On that OpenWrt build:

- `EnvVariable` on a first install is accepted, stored and not applied:
  the container starts with the defaults and reports nowhere. The cause
  is one early return in swmodd's container runner; with it corrected
  on the gateway the settings applied and the results above followed.
- The container has no `/etc/resolv.conf`. The probe falls back to its
  default gateway, which is the gateway's DNS forwarder there. Release
  0.1.0 did not, and needed `PROBE_RESOLVER`.

RDK-B takes no image and no install-time settings: the settings are the
`env` of the bundle's `config.json`, so a bundle is built per
configuration. A bundle is `config.json` and `rootfs/usr/bin/probe` in a
tar; this repository does not build one yet.

The prplOS run, made on release 0.1.0, is also in
[`compatibility.yaml`](compatibility.yaml), the form the cpecontainers
catalogue reads.

Nothing here says it runs on any other firmware, or on hardware. The
procedure is the template's
[testing guide](https://github.com/cpecontainers/app-template/blob/main/docs/testing.md).

## Build

```bash
cargo run -- --once                         # three samples, one line, exit
docker build --target binaries -o out .     # static binaries per architecture
```

## Releases

Each release publishes static binaries for armv7, aarch64 and x86_64
with `SHA256SUMS` and a build provenance attestation each, and an image
for the same architectures at `ghcr.io/cpecontainers/app-sample-probe:<version>`,
signed with cosign's keyless signing. `image.txt` on the release gives
the image by digest.

Each architecture's image is also tagged by itself, `<version>-amd64`,
`<version>-arm64` and `<version>-armv7`, for gateways whose puller
cannot read a multi-architecture image. `images-by-architecture.txt` on
the release lists them by digest, and each is signed.

```bash
gh attestation verify probe-aarch64-unknown-linux-musl --repo cpecontainers/app-sample-probe
cosign verify ghcr.io/cpecontainers/app-sample-probe@sha256:<digest> \
  --certificate-identity-regexp '^https://github.com/cpecontainers/app-sample-probe/' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

## Limitations

- Releases before 0.3.0 were signed when the organisation was named
  broadbandhub. To verify one, give
  `https://github.com/broadbandhub/app-sample-probe/` as the certificate identity.

- One host. Several hosts are several installs.
- `http://` collectors only: no TLS library is linked, so the
  credentials cross the network in the clear.
- IPv6 has been run on a workstation and not on gateway firmware; the
  harnesses have no IPv6 WAN.
- No package for RDK-B is built or released.
- Settings are read at start. Changing one is a reinstall.
- A resolver with a link-local IPv6 address in `resolv.conf` is not
  used.
