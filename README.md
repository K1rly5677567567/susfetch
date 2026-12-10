# SUSfetch

**Very SUS fetch for your system** — теперь на Rust 🦀

```
ඞ SUSfetch ඞ
SUSer    : k1rly@cachy-pc
SUStem   : Linux 7.3.8-1-cachyos
SUSistro : CachyOS
SUScessor: AMD Ryzen 7 4800H with Radeon Graphics (16) @ 4.3 GHz
SUSpu    : NVIDIA GeForce RTX 2060 with 6144MB SUSory
SUSpu    : AMD Renoir [Radeon Vega Series / Radeon Vega Mobile Series] with 512MB SUSory
SUSmory  : 9.4 GiB / 15.0 GiB
SUSme    : up 1d 0h
```

Никаких зависимостей, только стандартная библиотека Rust. Один бинарник, который
читает `/proc`, `/etc/os-release`, `nvidia-smi` и `lspci` — и ничего не ломает,
если чего-то из этого нет.

---

## RU

### Установка

Нужен Rust (cargo): <https://rustup.rs>

**Скриптом** (собирает и ставит в `/usr/local/bin`):

```bash
git clone https://github.com/K1rly5677567567/susfetch.git
cd susfetch
chmod +x install.sh
./install.sh
```

Скрипт сам вызовет `sudo` для установки. Другой префикс:
`PREFIX="$HOME/.local" ./install.sh`.

**Через cargo:**

```bash
cargo install --path .
```

**Вручную:**

```bash
cargo build --release
sudo install -Dm755 target/release/susfetch /usr/local/bin/susfetch
```

### Использование

```
susfetch [OPTIONS]
```

| Опция | Что делает |
| --- | --- |
| `--logo` | Показать ASCII-логотип SUSfetch |
| `--json` | Вывести информацию в JSON (удобно для скриптов и `jq`) |
| `--no-color` | Отключить цвета (также учитывается `NO_COLOR`) |
| `-h`, `--help` | Справка |
| `-V`, `--version` | Версия |

Пример JSON:

```json
{
  "user": "k1rly",
  "hostname": "cachy-pc",
  "os": "Linux",
  "kernel": "7.3.8-1-cachyos",
  "distro": "CachyOS",
  "cpu": "AMD Ryzen 7 4800H with Radeon Graphics",
  "cpu_cores": 16,
  "cpu_mhz": 4300,
  "memory_kb": { "total": 15762800, "available": 5923408 },
  "uptime_seconds": 86479.99,
  "gpus": [
    { "name": "NVIDIA GeForce RTX 2060", "vram_mb": 6144 }
  ]
}
```

### Откуда данные

* ОС и ядро — `/etc/os-release`, `/proc/sys/kernel/osrelease`
* Процессор — `/proc/cpuinfo`, `/sys/devices/system/cpu/cpu0/cpufreq`
* Память — `/proc/meminfo`
* Время работы — `/proc/uptime`
* GPU — `nvidia-smi` (точные имена и VRAM NVIDIA), `lspci -D -mm` (все
  видеокарты), VRAM AMD/Intel — `/sys/bus/pci/devices/*/mem_info_vram_total`

### Разработка

```bash
cargo test          # 25 тестов на парсеры и вывод
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
```

CI гоняет всё это на каждый push и PR. При пуше тега вида `v2.0.0` workflow
`Release` собирает бинарник и прикрепляет его к GitHub Release.

Протестировано на: **CachyOS / Arch Linux** (x86_64, NVIDIA + AMD iGPU).

---

## EN

### Installation

Requires Rust (cargo): <https://rustup.rs>

**With the installer** (builds and installs to `/usr/local/bin`):

```bash
git clone https://github.com/K1rly5677567567/susfetch.git
cd susfetch
chmod +x install.sh
./install.sh
```

The script uses `sudo` for the install step only. Custom prefix:
`PREFIX="$HOME/.local" ./install.sh`.

**With cargo:**

```bash
cargo install --path .
```

**Manually:**

```bash
cargo build --release
sudo install -Dm755 target/release/susfetch /usr/local/bin/susfetch
```

### Usage

```
susfetch [OPTIONS]
```

| Option | Description |
| --- | --- |
| `--logo` | Print the SUSfetch ASCII logo |
| `--json` | Print system information as JSON |
| `--no-color` | Disable ANSI colors (also honors `NO_COLOR`) |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print version |

### Where the data comes from

* OS / kernel — `/etc/os-release`, `/proc/sys/kernel/osrelease`
* CPU — `/proc/cpuinfo`, `/sys/devices/system/cpu/cpu0/cpufreq`
* Memory — `/proc/meminfo`
* Uptime — `/proc/uptime`
* GPU — `nvidia-smi` (exact NVIDIA names and VRAM), `lspci -D -mm` (all GPUs),
  AMD/Intel VRAM via `/sys/bus/pci/devices/*/mem_info_vram_total`

### Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
```

Tested on **CachyOS / Arch Linux** (x86_64, NVIDIA + AMD iGPU).

---

## History

* **v2.0.0** — full rewrite in Rust: no Python/GPUtil, no dependencies, colored
  output, `--json` and `--logo` flags, tests and CI. The Python version lives on
  in git history.
* **v1.x** — the original Python script.
