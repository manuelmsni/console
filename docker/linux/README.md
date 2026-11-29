# Escritorio Linux de pruebas

Debian con XFCE en un contenedor, visible desde el navegador. El código es el mismo que se
edita desde Windows; lo compilado en Linux se queda en un volumen de Docker.

En el equipo con Docker, desde esta carpeta:

```
cp .env.example .env      # y poner la contraseña, PUID y PGID
docker compose up -d --build
```

Abrir `https://<equipo>:3001/` (el certificado es propio: el navegador avisa) y, en una
terminal del escritorio:

```
cd /workspace/console
cargo test
cargo run
```

Al terminar, apagarlo con `docker compose stop`. Para compilar y pasar tests sin escritorio,
ver `docker/build/`.

Solo para la red local: no abrir el puerto a Internet. El escritorio tiene `sudo` sin
contraseña.
