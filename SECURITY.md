# Security

[**English**](SECURITY.md) · [Polski](SECURITY.pl.md)

Screenry changes the picture on every connected screen, so a mistake can leave someone without a usable display.
The rules below are binding for every change to the code; a deviation needs the owner's explicit approval.

## Reporting a vulnerability

Please use **GitHub private vulnerability reporting** (Security tab → *Report a vulnerability*) instead of a
public issue.

## 1. Switching layouts

1. Save the current layout to disk before any change.
2. Match monitors to the profile. An uncertain match is never applied automatically.
3. Validate the layout with the system before applying it. A failed validation changes nothing.
4. Apply it, read the result back and compare. A different result means restoring the previous layout.
5. A new or changed profile must be confirmed. No answer within 15 seconds restores the previous layout.
6. Only a confirmed layout is saved permanently in the system.

Also:

- The last working screen is never turned off.
- An emergency shortcut turns on every connected monitor.
- Only one switch runs at a time. Changes caused by Screenry itself never trigger a rule.
- A manual switch always wins over a rule.
- In a remote session Screenry changes nothing and says why.

## 2. System access

- Public, documented system APIs only. Anything else is an experimental option, off by default and labelled.
- No administrator rights, no drivers, no services, no code injection.
- Rules may read the name and path of a program. Never its memory, window titles or input.

## 3. Data and network

- No account and no telemetry. No network unless the user clicks to check for updates.
- Profiles stay on the computer. Monitor serial numbers are hidden in diagnostic output and left out of exports
  unless the user chooses to keep them.
