# What a gateway gives an app

An app is installed into an execution environment the gateway's
firmware provides: usually an unprivileged Linux container with its own
root filesystem and little else. What follows is what to expect from
one and what to check, written from installs on open gateway firmware.

Two rules first.

**What an app can do is a property of a firmware build, not of a
model.** The same hardware with another operator's firmware may have a
different execution environment or none. Say which build something was
run on, and promise nothing about another.

**Check by what the app does, not by what the gateway's tables say.**
The software modules tables report that a container exists and a
process is running. They do not report that it has a network, can reach
anything, or is doing its job. Every failure below except one leaves
the deployment unit `Installed` and the execution unit `Active`.

## What to expect

- **Its own root filesystem and nothing of the host's.** No shell, no
  `ping`, no resolver library, often no `/etc/resolv.conf`. What the
  app needs, it carries.
- **No privileges.** No `CAP_NET_RAW`, so no raw sockets and usually no
  ping socket. Time a TCP connect instead and report which was used.
- **A few megabytes.** Memory and disk limits are set by the firmware.
  Read `Device.SoftwareModules.ExecEnv.{i}.AvailableMemory` and
  `AvailableDiskSpace` before choosing what to install.
- **Output goes nowhere.** stdout and stderr are often discarded. An
  app that only prints cannot be seen from outside the gateway.
- **A network only if the install asks for one,** and then usually on a
  bridge behind the gateway, with a private address. An app measuring
  from there measures from inside the home, not from the line.
- **The gateway's firewall applies.** What leaves the container's
  bridge for the WAN is the firmware's decision.

## prplOS 5.2.1

Observed on the prpl Foundation's x86-64 image, execution environment
`generic` (`lxc:5.0.3`).

- **Wait for the execution environment before installing.** After a
  boot, `Device.SoftwareModules.ExecEnv.1.Status` takes about a minute
  to read `Up`, and an `InstallDU()` sent before then times out. On
  some first boots of a new gateway the execution environment never
  appears at all, and installs fail with fault 7223 until the gateway
  is rebooted.
- **The UUID must be version 5.** A random one is refused with fault
  7002. This is the one failure that reports itself.
- **Without `NetworkConfig` the container has a loopback interface
  only.** The app starts and every measurement fails.
- **`NetworkConfig` is one table, not a list.** Written as
  `[{AccessInterfaces=[...]}]` the install succeeds and the setting is
  dropped. Read `ExecutionUnit.{i}.NetworkConfig.` back to see it took.
- **`Lan` alone reaches the gateway and nothing beyond it.** The
  gateway's resolver answers, so DNS measures, while everything bound
  for the WAN is dropped. Add `Wan`.
- **`EnvVariable` is a list of `Key` and `Value`,** and is how settings
  reach the app.
- **A USP Service needs the Broker's sockets asked for:**
  `HostObject=[{Source="/var/run/usp", Destination="/run/usp", Options="type=mount,bind,create=dir"}]`.
- An uninstall stops the process, an app comes back by itself after a
  reboot, and two apps run side by side.

## An app that cannot be reached by the Controller

On a gateway with a USP Broker, an app can register its own objects and
a Controller reads, configures and commands it through the gateway's
agent. Without one, the app needs three things of its own: somewhere to
report to, an identity the receiver can check, and a way to be given
settings. The heartbeat in this template has the first only. Design
the other two before putting an app on a fleet.
