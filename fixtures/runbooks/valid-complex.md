# Deploy

This ordinary example is inert:

```bash
printf 'do not run\n'
```

- Nested executable step:

  ````bash hermetic:step id=prepare.target
  value="literal ``` inside"
  printf '%s\n' "$value"
  ````

```bash hermetic:step id=verify-target
printf 'ready\n'
```
