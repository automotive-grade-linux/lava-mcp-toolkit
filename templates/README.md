# templates/

Job and test-definition YAML templates. Two deploy patterns are covered,
since which one applies depends on the device type, not on preference:

| Template | Deploy method | Use for |
|---|---|---|
| `job-qemu-agl.yaml` | `to: tmpfs` + `lava-xnbd` protocol | QEMU / emulated devices |
| `job-generic-device.yaml` | `to: nbd` (true NBD-root boot) | Physical hardware where the LAVA lab supports NBD-root (e.g. AGL's Raspberry Pi 5 CI) |
| `job-generic-device-tftp-nfsroot.yaml` | `to: tftp` + NFS-root | Physical hardware where the lab supports NFS-root instead |
| `testdef-template.yaml` | n/a | Test *shell* definition (the thing a job's `test.definitions[].path` points at), not a job definition |

Check your device-type's actual template (`GET /devicetypes/{name}/`, or
`lavacli device-types template get <name>`) to see which deploy method your
lab actually supports before picking one — not every LAVA lab enables NBD
for every board.

## `examples/`

Two **verbatim, known-working** job definitions (not fill-in-the-blank
templates) that the two templates above were genericized from:

- `examples/agl-qemuarm64-flutter-snapshot.yaml` — the source for
  `job-qemu-agl.yaml`. One fix applied versus the original: it had two
  separate top-level `context:` keys, which is invalid — YAML mappings
  can't have duplicate keys, and most parsers (LAVA included) silently
  keep only the last one, so the first block's `extra_kernel_args` was
  being silently dropped. Merged into a single `context:` block here.
- `examples/agl-raspberrypi5-nbd-snapshot.yaml` — the source for
  `job-generic-device.yaml`, included as-is.

Useful as a known-good starting point to diff against if a genericized
template isn't booting and you're not sure whether the problem is your
fill-in-the-blank values or something structural.

## Validating a filled-in template

Before submitting, at minimum check the YAML parses and — importantly —
has no duplicate top-level keys (a mistake that silently drops data rather
than erroring, as above):

```
python3 -c "
import yaml
class D(yaml.SafeLoader): pass
def cm(loader, node, deep=False):
    m = {}
    for k, v in node.value:
        key = loader.construct_object(k, deep=deep)
        if key in m: raise ValueError(f'duplicate key: {key!r}')
        m[key] = loader.construct_object(v, deep=deep)
    return m
D.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, cm)
yaml.load(open('your-job.yaml'), Loader=D)
print('OK')
"
```
Or use `lavacli jobs validate your-job.yaml` if you have lavacli installed
— it validates against LAVA's actual schema, which catches more than a
plain YAML syntax check.
