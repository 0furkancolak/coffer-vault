<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Coffer Vault</h1>

`.env` dosyanızı age ile şifreli tutar, değişkenleri yalnızca çalıştırdığınız komuta verir.

[Web sitesi](https://coffer-vault.nafru.com/) | [İndirme](https://github.com/0furkancolak/coffer-vault/releases/latest) | [Destek](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Sürüm](https://img.shields.io/github/v/release/0furkancolak/coffer-vault)](https://github.com/0furkancolak/coffer-vault/releases/latest)
[![CI](https://github.com/0furkancolak/coffer-vault/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/coffer-vault/actions/workflows/ci.yml)
[![Lisans](https://img.shields.io/badge/Lisans-Apache--2.0-blue)](LICENSE)

</div>

![Coffer Vault kasadaki adları listeliyor, değerleri göstermeden üretim kasasıyla karşılaştırıyor ve değişkenlerle bir komut çalıştırıyor](docs/ekran.png)

## Neden

Veritabanı adresi, API anahtarı ve oturum sırrı proje klasörünüzde düz metin olarak duruyor. Dosya yanlışlıkla commit edilebilir ya da bir yedeğe girebilir. Ekipten biri istediğinde de çoğu zaman sohbetten gönderilir.

Coffer Vault dosyayı [age](https://age-encryption.org) ile şifreler ve açık halini siler. Değişkenler yalnızca siz bir komut çalıştırırken ve yalnızca o komuta verilir. Şifreli dosya git'te durabilir, ekipten herkes onu kendi anahtarıyla açar.

## Özellikler

- **Yalnızca adlar görünür.** Hiçbir komut değer yazdırmaz ya da argüman olarak almaz. Değerler gizli istemden, borudan veya dosyadan okunur.
- **Sıradan bir age dosyasıdır.** Kasa `age -d` ile de açılır. Projede kendi yazılmış şifreleme kodu yoktur.
- **Diske açık metin yazmadan düzenler.** `set`, `generate`, `rename`, `unset`, `merge` ve tam ekran `browse` doğrudan kasayı değiştirir.
- **Birden çok ortam.** `--env prod`, `.env.prod.age` dosyasını kullanır. `diff prod` iki kasayı adlarıyla karşılaştırır, `--overlay` kasaları üst üste koyar.
- **Birden çok kişi.** Kasayı kimin anahtarının açacağı `add-recipient` ve `remove-recipient` ile belirlenir.
- **CI için denetimler.** `check` adları `.env.example` ile karşılaştırır, `doctor` sık yapılan hataları arar. İkisi de sorun varsa 3 koduyla çıkar.
- **Dikkatli yazar.** Asıl `.env`, yeni kasa anahtarınızla açılıp karşılaştırıldıktan sonra silinir. Yarıda kesilen bir yazma eski kasayı bozmaz.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile:

```sh
brew install 0furkancolak/tap/coffer-vault
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install coffer-vault
```

**Kurulum dosyaları ve arşivler** [son sürümün sayfasındadır](https://github.com/0furkancolak/coffer-vault/releases/latest):

| Sistem | Dosya |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, yalnızca sizin kullanıcınız için kurar ve programı `PATH` değerine ekler |
| Debian ve Ubuntu (x86_64) | `.deb` |
| Diğer Linux sistemleri (x86_64, glibc 2.35 veya yenisi) | `.tar.gz` |

Mac paketi imzalı ve Apple onaylıdır. Windows dosyaları imzasızdır, elle indirdiğiniz dosyayı ilk açışınızda Windows uyarır. İndirdiğiniz dosyanın bozulmadığını aynı sayfadaki `SHA256SUMS` ile denetleyebilirsiniz.

**Kaynaktan** kurmak için Rust 1.89 veya yenisi gerekir:

```sh
git clone https://github.com/0furkancolak/coffer-vault
cd coffer-vault
cargo install --locked --path .
```

## Hızlı başlangıç

```sh
coffer-vault init                      # özel anahtarınızı oluşturur, açık anahtarı yazdırır
coffer-vault encrypt                   # .env dosyasını .env.age yapar, sonra .env'i siler
coffer-vault run -- ./sunucu           # değişkenleri yalnızca bu komuta verir
coffer-vault set PORT                  # değeri göstermeden sorar, ekler ya da değiştirir
coffer-vault list                      # adları yazdırır
coffer-vault doctor                    # sık yapılan hataları arar
```

`encrypt`, kasa yazıldıktan sonra açık `.env` dosyasını **siler**. `--keep-source` ile dosya yerinde kalır.

Özel anahtarınız `~/.config/coffer-vault/identity.txt` dosyasındadır, güvenli bir yerde bir kopyasını tutmanız önerilir. `init --passphrase` bu dosyayı parolayla korur. Bütün anahtarları kaybolan bir kasa ya da unutulan bir parola kurtarılamaz.

Ekipten birini eklemek için, onun bilgisayarında `coffer-vault public-key` ile yazdırılan açık anahtarı kullanabilirsiniz:

```sh
coffer-vault add-recipient "$(cat arkadas.pub)"
```

## Sınırlar

- **Parola koymazsanız özel anahtar diskte açık durur.**
- **Çıkarılan kişiler kasanın eski kopyalarını açabilir.** Biri ayrıldığında gizli değerlerin de değiştirilmesi gerekir.
- **`.env` dosyasını silmek bütün izleri yok etmez.** Disk bloklarında, yedeklerde, anlık görüntülerde ve git geçmişinde eski kopyalar kalabilir. `doctor` git geçmişindeki açık `.env` dosyasını bildirir ama temizlemez.
- **age kasayı kimin yazdığını kanıtlamaz.** Açık anahtarınızı bilen ve dosyaya yazabilen biri kasayı kendi hazırladığıyla değiştirebilir.
- Çalışan komutun ortamını aynı kullanıcının diğer süreçleri ve root okuyabilir. macOS ve Linux'ta değerler bellekten silinmez.
- exFAT diskte macOS yeni kasa veya anahtar oluşturamaz, Windows ise anahtarı kullanamaz.
- SSH ve eklenti anahtarları desteklenmez. Klasik `age1...` anahtarları ile yeni `age1pq` anahtarları aynı kasada bulunamaz.
- `$EDITOR` ile düzenleme ve klasöre girince otomatik yükleme bilerek yoktur.
- **Windows'ta henüz elle kullanılmadı.** Testler orada GitHub'ın Windows Server 2022 makinesinde koşar. Mac paketinin Intel bölümü yalnızca Rosetta ile açılıp sürümüne bakılarak denendi, gerçek bir Intel Mac'te kullanılmadı.

Her sistemle ilgili ayrıntılar [tam listededir](docs/usage.tr.md#sınırlar).

## Belgeler

- [Kullanım kılavuzu](docs/usage.tr.md): bütün komut ve seçenekler, ortamlar, git diff, parola, `.env` biçimi, nasıl çalıştığı ve sınırların tam listesi.
- [Değişiklikler](CHANGELOG.md) (İngilizce)
- [Güvenlik](SECURITY.md) (İngilizce)

## Katkı

Hataları ve önerilerinizi [issue](https://github.com/0furkancolak/coffer-vault/issues) olarak yazabilirsiniz. Değişiklik göndermeden önce `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` ve `cargo test --locked` komutlarının temiz geçmesi beklenir. Güvenlik sorunları herkese açık bir issue olarak yazılmamalıdır, nasıl özel olarak bildirileceği [SECURITY.md](SECURITY.md) dosyasındadır.

## Destek

Coffer Vault ücretsizdir. İşinize yarıyorsa [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destek olabilirsiniz, olmasanız da bütün özellikler ücretsiz kalır.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki kütüphanelerin lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.

Geliştiren: [Nafru](https://nafru.com). Diğer konular için [iletişim sayfasını](https://nafru.com/tr/iletisim) kullanabilirsiniz.
