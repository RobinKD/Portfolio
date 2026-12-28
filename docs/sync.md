# Synchronisation between two devices

How `crates/sync` pairs two devices and carries data between them. What the data is, how it is checked and merged, and where keys are saved is the business of the application.

## In short

- No server, no account, nothing on the internet. Two devices on the same local network talk to each other directly.
- They are paired once with a code shown on one and scanned or typed on the other. Each then knows the public key of the other, which authenticates every later session.
- A session is one exchange: each device sends one stream of bytes with a purpose, a version and a length. The device that connected sends first.
- All cryptography is the [Noise protocol framework](https://noiseprotocol.org/noise.html), as implemented by the crate `snow`, with X25519, ChaCha20-Poly1305 and BLAKE2s.

## Pairing

The code holds a random secret of 80 bits and the address and port of the device that shows it. The table in `crates/sync/src/code.rs` gives its format. Written, it has 24 characters for an address in 192.168.0.0/16 and 25 in the other private ranges, without I, L, O and U, with a checksum that finds every wrong or swapped character.

The handshake is `Noise_XXpsk0`, whose pre-shared key is the secret. The first message already proves knowledge of the secret, so a wrong code gets no answer. The public keys travel encrypted. Each device then gives its name and port.

A code ends with its first success, after the time the application chose, after 5 wrong secrets, or when the user closes the pairing. The device that shows the code is the one that must be reachable: if a firewall protects the computer, the phone shows the code.

## Session

The handshake is `Noise_XK`: the device that connects already knows the public key of the other, whose first answer proves that it is the right one. It shows its own key last, encrypted. New keys for each session give forward secrecy: a private key stolen later does not open recorded sessions.

| Step | From | Messages |
|---|---|---|
| 1 | both | handshake, 3 messages of fixed size |
| 2 | listener | accepted, busy, or unknown device |
| 3 | both | port, clock, version, length and purpose |
| 4 | caller | data in messages of up to 64 KiB, end |
| 5 | listener | data, end |
| 6 | caller | all received |

Different purposes or versions stop both sides at step 3. Either side can stop at any time, which the other is told. Data counts only once the whole exchange succeeded. If the very last message is lost, the caller has succeeded and the listener has not: the next synchronisation repairs that.

One session at a time on a device; a third device is told to wait. If both users start at once, both devices keep the connection started by the one with the smaller public key, or the other one if a firewall stops it.

Every handshake starts with 8 bytes in clear: `PFSYNC`, the version of the protocol and the kind of handshake. They are bound into the handshake, and there is no negotiation: another version is refused, so nobody on the way can choose an older one.

## Network

| | |
|---|---|
| Ports | 27483, else 27484 or 27485, the same for TCP (connections) and UDP (searches) |
| Listens | only while a `Listener` exists; on the private IPv4 addresses of the device, except those of the mobile network, VPNs, containers and virtual machines, recognised by the kind or the name of the network |
| Talks to | private and link-local IPv4 addresses only; a network with only IPv6 does not work |

A device whose address has changed is searched for: each of the 254 addresses around that of the searching device gets the first message of an `XK` handshake by UDP, up to 3 times on each of the 3 ports. Only the device searched can read it and answer. Others see that this protocol is used, but neither a name nor anything that stays the same from one search to the next.

Asking each address, rather than broadcasting, has two advantages. Android needs no other permission than `INTERNET`, and the firewall of the searching device lets the answers in. So a computer behind a firewall that refuses connections can pair and synchronise if it is the one that starts. To start from the phone as well, both TCP and UDP must be open on the port.

## Limits

| Before the other side is authenticated | |
|---|---|
| Connections | 8 at a time, 3 from one address |
| Time for the whole handshake | 5 seconds |
| Size | exactly the 3 messages, of 56, 48 or 96, and 64 bytes; nothing to parse |
| Answer to a stranger | none; the same whether or not a code is shown |

| Afterwards | |
|---|---|
| Size | messages of 64 KiB; no more data than announced, nor than the application accepts |
| Time | 60 seconds for the other device to be ready and for the first message after each change of direction, 20 for each other message, 15 minutes in all |

## Threat model

| Threat | What protects, and what remains |
|---|---|
| Someone listens on the wifi | Everything after the 8 first bytes is encrypted or random. They see that two addresses synchronise, when, and how much. |
| Someone changes, repeats, cuts or redirects messages | Every change makes the handshake or the message fail, and nothing incomplete is used. They can prevent a synchronisation, not alter it. A recorded first message gets one answer each time it is repeated, which tells nothing but that the device is there. |
| Someone follows a device | Its open port shows to anyone on the network that the application is in use. Whoever recorded a search can repeat it later, on any network, to learn whether the device searched is listening there. |
| Someone guesses the code | 80 bits, 5 attempts, a few minutes. A recorded pairing allows guesses without limit, but 2^80 of them, and the secret opens nothing afterwards. |
| Someone sees the code while it is valid | They can pair instead of the owner, whose own attempt then fails. The application must name the device just paired, so that the owner can forget it. Someone who also redirects the connections of the wifi can pair with both devices and stay between them unnoticed: do not show the code to others. |
| Someone finds the code after its use | It is worth nothing, not even to read a recording of the pairing. |
| Lost or stolen phone | Whoever unlocks it has its data, and its key: they can synchronise with the other device on the same network while it listens. Forgetting the phone on the other device ends this at once, a session under way included. |
| Forgotten device | Gets no data. It still knows the public key, so on the same network it can find out that the device is listening. |
| Malicious paired device | It is trusted with all data. It cannot exceed the limits, nor crash the parsers. What it sends must be checked like a foreign backup before it is merged. |
| Flood of connections | Costs a bounded amount of memory and threads. It can fill the places for new connections, and use up the attempts of a code, for which 5 connections are enough: pairing or synchronising then fails while it lasts. |
| Another application on the device | Can connect like anyone on the network, without a key. Reading the private key is prevented by where the application saves it. |

Not protected: who reads the memory of the application, since `snow` does not erase its keys after use; the quality of the random numbers of the system; X25519 against a future quantum computer, for recorded sessions.

## Dependencies

| Crate | For | License |
|---|---|---|
| `snow` | Noise; only the algorithms used, all in Rust | Apache-2.0 or MIT |
| `getrandom` | Secrets and keys, from the system | MIT or Apache-2.0 |
| `if-addrs` | Addresses of the device, which the standard library does not give | MIT or BSD-3-Clause |
| `qrcode` | Modules of the QR code; the image is drawn here | MIT or Apache-2.0 |
| `zeroize` | Erases the private key held by this crate | Apache-2.0 or MIT |

Not taken: TLS, which needs certificates and has no pairing by a short code; mDNS, which announces a name and a service to everyone and needs a multicast lock on Android; an asynchronous runtime, for at most a few connections.
