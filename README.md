# probe

A DNS and reachability probe for broadband gateways. Every interval it
times one DNS lookup and one round trip to the address the lookup
returned, and every window it reports the totals: to stdout, and to a
collector over HTTP when one is set.

It answers one question from where the subscriber's traffic starts: can
this gateway resolve a name and reach a host, and how long does each
take. It is built from the
[broadbandhub app template](https://github.com/broadbandhub/app-template).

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
| `PROBE_RESOLVER` | Resolver address | first `nameserver` in `/etc/resolv.conf` |
| `PROBE_COLLECTOR_URL` | `http://` URL each window is posted to. A `user:password@` in it is sent as HTTP Basic | none |

Point `PROBE_HOST` at something the ISP runs. A fleet of gateways
probing a public host every five seconds is a load on someone else.

## Output

One line a window. This one came from a prplOS gateway:

```json
{"app":"probe","version":"0.0.0","time":1796939017,"host":"example.com","ip_version":4,"resolver":"192.168.3.1","dns":{"sent":6,"received":6,"min_us":134,"mean_us":321,"max_us":1183},"dns_error":null,"reach":{"sent":6,"received":6,"min_us":11895,"mean_us":184941,"max_us":1047128},"reach_method":"tcp"}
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
  URL="docker://ghcr.io/broadbandhub/probe:<version>",
  UUID="<a version 5 UUID>",
  ExecutionEnvRef="generic",
  NetworkConfig={AccessInterfaces=[{Reference="Lan"},{Reference="Wan"}]},
  EnvVariable=[{Key="PROBE_HOST",Value="<host>"},
               {Key="PROBE_COLLECTOR_URL",Value="http://<user>:<password>@<collector>/reports"}])
```

What a gateway gives an app, and the installs that fail without saying
so, are in the template's
[gateway notes](https://github.com/broadbandhub/app-template/blob/main/docs/gateways.md).

## Where it has run

| Firmware build | Result |
|---|---|
| prplOS 5.2.1 `r0+32319-24d86c7a82`, x86-64, emulated ([cpe-labs](https://github.com/ispx-limited/cpe-labs) harness) | Installed by `InstallDU()`. DNS 6 of 6 and TCP 6 of 6 a window. A report a window at a receiver outside the gateway, with its credentials. Back by itself 55 seconds after a reboot. No report after `Uninstall()`. ICMP not available: the container may not open a ping socket. |

Nothing here says it runs on any other firmware. The procedure is the
template's
[testing guide](https://github.com/broadbandhub/app-template/blob/main/docs/testing.md).

## Build

```bash
cargo run -- --once                         # three samples, one line, exit
docker build --target binaries -o out .     # static binaries per architecture
```

## Releases

Each release publishes static binaries for armv7, aarch64 and x86_64
with `SHA256SUMS` and a build provenance attestation each, and an image
for the same architectures at `ghcr.io/broadbandhub/probe:<version>`,
signed with cosign's keyless signing. `image.txt` on the release gives
the image by digest.

```bash
gh attestation verify probe-aarch64-unknown-linux-musl --repo broadbandhub/probe
cosign verify ghcr.io/broadbandhub/probe@sha256:<digest> \
  --certificate-identity-regexp '^https://github.com/broadbandhub/probe/' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

## Limitations

- One host. Several hosts are several installs.
- `http://` collectors only: no TLS library is linked, so the
  credentials cross the network in the clear.
- IPv6 has been run on a workstation and not on gateway firmware; the
  harness has no IPv6 WAN.
- Settings are read at start. Changing one is a reinstall.
- A resolver with a link-local IPv6 address in `resolv.conf` is not
  used.
