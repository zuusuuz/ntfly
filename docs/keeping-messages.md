# Keep messages on the server for longer

When your computer is off, asleep or offline, the ntfy server keeps new messages for you, and Ntfly fetches them when it is connected again. A server keeps them only for a limited time: **12 hours**, unless its owner changed that. Older messages are deleted on the server, and no app can get them any more.

If your computer is off for a whole weekend, set the server to keep messages for at least 3 days.

Ntfly shows how long each of your servers keeps messages in **Settings**, **Servers and accounts**, **While your computer is off**.

- [ntfy.sh](#ntfysh)
- Your own server: [Docker Compose](#docker-compose) · [Docker without Compose](#docker-without-compose) · [Debian, Ubuntu, Fedora, Arch](#linux-packages) · [NixOS](#nixos) · [Windows](#windows) · [Kubernetes](#kubernetes) · [TrueNAS](#truenas) · [Unraid](#unraid)
- [Good to know](#good-to-know)

## ntfy.sh

You cannot change this on ntfy.sh. It keeps messages for 12 hours. Scheduled messages are kept for 12 hours after they were sent out. If you have a paid plan, look in the settings of Ntfly for the time that applies to you.

If that is too short, run [your own ntfy server](https://docs.ntfy.sh/install/). It is free, and a small computer such as a Raspberry Pi is enough.

## Your own server

The setting is called `cache-duration`. Write the time as a number and a letter: `30m` is 30 minutes, `12h` is 12 hours and `3d` is 3 days. You can set it in the server's file `server.yml`, or as the environment variable `NTFY_CACHE_DURATION`. Use one of them, not both.

The server also needs a `cache-file`. Without one, it keeps messages only in memory, and they are lost each time the server restarts. The examples below set both.

### Docker Compose

Add the two `NTFY_CACHE` lines and the `/var/cache/ntfy` folder to your `docker-compose.yml`, and keep your other lines as they are:

```yaml
services:
  ntfy:
    image: binwiederhier/ntfy
    command: serve
    environment:
      NTFY_CACHE_DURATION: 3d
      NTFY_CACHE_FILE: /var/cache/ntfy/cache.db
    volumes:
      - ./cache:/var/cache/ntfy
      - ./etc:/etc/ntfy
```

Then, in the same folder:

```sh
docker compose up -d
```

`docker compose restart` is not enough, because it does not read the changed file.

If your container has a `server.yml` in the folder that is mapped to `/etc/ntfy`, you can change that file [as on Linux](#linux-packages) instead. Then `docker compose restart` is the right command.

### Docker without Compose

The setting of a container cannot be changed later, so remove the container and make it again with the new one. Use the command that you started ntfy with, and add the two `NTFY_CACHE` lines and the folder for the messages:

```sh
docker stop ntfy
docker rm ntfy
docker run -d --name ntfy --restart unless-stopped \
  -p 80:80 \
  -e NTFY_CACHE_DURATION=3d \
  -e NTFY_CACHE_FILE=/var/cache/ntfy/cache.db \
  -v /var/cache/ntfy:/var/cache/ntfy \
  -v /etc/ntfy:/etc/ntfy \
  binwiederhier/ntfy serve
```

Portainer has the same settings when you edit the container, under **Env** and **Volumes**.

### Linux packages

This is for ntfy from a `.deb` or `.rpm`, or from the Arch repositories. Open the file `/etc/ntfy/server.yml`:

```sh
sudo nano /etc/ntfy/server.yml
```

Find the lines `cache-file` and `cache-duration`, remove the `#` in front of them, and change them to:

```yaml
cache-file: "/var/cache/ntfy/cache.db"
cache-duration: "3d"
```

Then restart the server:

```sh
sudo systemctl restart ntfy
```

If you run the `ntfy` program by yourself instead, you can also write `ntfy serve --cache-duration 3d --cache-file /var/cache/ntfy/cache.db`.

### NixOS

In your `configuration.nix`:

```nix
services.ntfy-sh.settings.cache-duration = "3d";
```

Then run `sudo nixos-rebuild switch`.

### Windows

Open `C:\ProgramData\ntfy\server.yml` with an editor that you started as administrator, and set:

```yaml
cache-file: "C:/ProgramData/ntfy/cache.db"
cache-duration: "3d"
```

If ntfy runs as a service, restart it in a terminal that you opened as administrator:

```bat
sc stop ntfy
sc start ntfy
```

### Kubernetes

If your ntfy gets its `server.yml` from a ConfigMap, add `cache-duration: "3d"` and `cache-file: "/var/cache/ntfy/cache.db"` to that file. Otherwise, set them as environment variables of the container:

```yaml
env:
  - name: NTFY_CACHE_DURATION
    value: "3d"
  - name: NTFY_CACHE_FILE
    value: /var/cache/ntfy/cache.db
```

The folder `/var/cache/ntfy` needs a volume that outlives the pod. After a change of a ConfigMap, start the pods again, for example with `kubectl rollout restart deployment ntfy` (or `statefulset ntfy`).

### TrueNAS

Under **Apps**, choose ntfy and click **Edit**. Under **Additional Environment Variables**, add one with the name `NTFY_CACHE_DURATION` and the value `3d`, and save.

### Unraid

On the **Docker** page, click the icon of ntfy and choose **Edit**. Click **Add another Path, Port, Variable, Label or Device**, choose **Variable**, enter the key `NTFY_CACHE_DURATION` and the value `3d`, and click **Apply**.

## Good to know

- **Only new messages are kept for longer.** When a message arrives, the server decides when to delete it. The change does not apply to messages that are already there.
- **Check that it worked.** Open **Settings**, **Servers and accounts** in Ntfly. The new time is shown under **While your computer is off**.
- **Attachments have a time of their own.** The server deletes files after 3 hours. The setting for that is `attachment-expiry-duration`, or `NTFY_ATTACHMENT_EXPIRY_DURATION`. Files are never kept for longer than the message.
- **Tiers come first.** If you gave your ntfy user a tier, the time of the tier applies: `ntfy tier change --message-expiry-duration=3d NAME`, with the code of your tier in place of `NAME`.
- **Messages take little space.** Ten thousand of them are usually a few megabytes. Attachments are kept apart from them.
- `0` turns the cache off. Then you miss everything that is sent while your computer is not connected.

The ntfy documentation has more about the [message cache](https://docs.ntfy.sh/config/#message-cache) and [all settings](https://docs.ntfy.sh/config/#config-options).
