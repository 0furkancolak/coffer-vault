# coffer-vault

`.env` dosyasını [age](https://age-encryption.org) ile şifreli saklayan küçük bir komut satırı aracı. Değişkenler diske açık yazılmadan tek bir komuta verilir. direnv ile age'in birlikte yaptığı işin sade hâlidir.

- Dosyayı bir veya daha çok açık anahtara şifreler.
- Tek bir değeri, dosyayı diske açmadan değiştirir.
- Değişken adlarını listeler, değerleri göstermez.
- Değişkenleri yalnızca çalıştırılan komuta verir.

## Çalıştırma

Rust 1.89 veya daha yenisi gerekir. `cargo install --locked --path .` ile kurulabilir.

```console
$ coffer-vault init
Private key written to /home/ali/.config/coffer-vault/identity.txt. Public key:
age1pq1dujyzr54ynu23wawq4fu94gct054xgdux...

$ cat .env
# db
export DB_URL="postgres://u:demo@h/x" # c
PORT=8080

$ coffer-vault encrypt
Encrypted 2 variables to .env.age for 1 recipients.
Deleted plaintext .env.

$ coffer-vault list
DB_URL
PORT

$ coffer-vault set PORT
Value for PORT:
Updated PORT in .env.age.

$ coffer-vault run -- sh -c 'echo $PORT'
9999
```

`encrypt`, vault yazıldıktan sonra açık `.env` dosyasını **siler**. Dosya `--keep-source` ile yerinde bırakılabilir.

| Komut | İş |
| --- | --- |
| `init` | Özel anahtar dosyası oluşturur (izin 0600), açık anahtarı yazdırır. Var olan anahtarın üzerine yazmaz. |
| `encrypt [KAYNAK]` | Kaynağı (varsayılan `.env`) şifreler. Var olan vault yalnızca `--force` ile değişir. |
| `set AD` | Değişkeni değiştirir, yoksa sona ekler. Değer gizli istemden veya stdin'den okunur. |
| `list` | Adları dosyadaki sırayla yazdırır. |
| `run -- KOMUT` | Komutu, vault'taki değişkenler ortamına eklenmiş olarak çalıştırır. |

Vault yolu `--file` ile (varsayılan `.env.age`), özel anahtar yolu `--identity` veya `COFFER_VAULT_IDENTITY` ile seçilebilir.

### Birden çok kişi

Açık anahtarlar yaklaşık 2000 karakter olduğu için dosyadan okumak rahattır. `-r` verildiğinde yalnızca sayılan anahtarlar kullanılır, bu yüzden kendi anahtarınızı da eklemeniz gerekir:

```sh
coffer-vault init > ben.pub      # anahtar önceden varsa identity.txt dosyasının ilk satırında yazar
coffer-vault encrypt -r "$(cat ben.pub)" -r "$(cat ayse.pub)"
```

Alıcı listesi sonradan şöyle değiştirilebilir. Açık metin yalnızca borudan geçer, bunun için `age` komutu gerekir:

```sh
age -d -i ~/.config/coffer-vault/identity.txt .env.age |
  coffer-vault encrypt /dev/stdin --keep-source --force -r "$(cat ben.pub)"
```

## Nasıl çalışır

**Şifreleme.** Tamamı `age` crate'indedir, bu projede kriptografik kod yoktur. age'in hibrit (kuantum sonrası) `age1pq` anahtarları kullanılır. Vault sıradan bir age dosyasıdır ve `age -d` ile açılabilir (age 1.3.2 ile denendi). age, bir dosyanın kimlere şifrelendiğini göstermez. `set` herkese yeniden şifreleyebilsin diye alıcı listesi şifreli metnin ilk satırında yorum olarak durur.

**Yazma.** Yeni içerik aynı klasörde geçici dosyaya yazılır, diske işlenir ve eskisinin yerine taşınır. İşlem yarıda kesilirse eski vault olduğu gibi kalır. Geçici dosyada da yalnızca şifreli metin bulunur. Eşzamanlı düzenlemeler klasör kilidiyle sıraya girer, kilit 10 saniyede alınamazsa hata verilir.

**Açık dosyanın silinmesi.** `encrypt`, `.env` dosyasını silmeden önce şifreli metni sizin anahtarınızla açar ve içeriğin aynı olduğunu doğrular. Açamıyorsa hiçbir şeyi değiştirmez.

**`run`.** coffer-vault kendini komutla değiştirir (`exec`). Arada bekleyen ikinci bir süreç kalmaz, sinyaller ve çıkış kodu doğrudan komuta aittir. Komut bulunamazsa 127, çalıştırılamazsa 126 döner. Aynı adlı değişken ortamda da varsa vault'taki değer geçerli olur.

**Değerlerin gizliliği.** Değer hiçbir komutta argüman olarak alınmaz. Hata iletileri satır numarasını ve sorunun türünü söyler, satırın içeriğini veya yanlış yazılan argümanı tekrarlamaz.

### `.env` biçimi

- `AD=değer`, isteğe bağlı `export` ön eki ve `=` çevresinde boşluk kabul edilir.
- `#` satır başında veya boşluktan sonra yorum başlatır. `RENK=#fff` değerini korur.
- Tek tırnak içi olduğu gibi okunur. Çift tırnakta `\n`, `\r`, `\t`, `\\`, `\"`, `\$` ve `` \` `` çözülür. İki tür de birden çok satıra yayılabilir.
- Eşittir işareti olmayan satır, geçersiz ad, kapanmayan tırnak, tırnaktan sonra gelen metin ve tekrar eden ad, satır numarasıyla reddedilir.

## Sınırlar

- **macOS'ta çalıştırılması denenmedi.** Linux'ta geliştirildi ve test edildi. `aarch64-apple-darwin` hedefi için yalnızca `cargo clippy` geçti. macOS'a özgü kod yoktur. Windows desteklenmez.
- Yalnızca `age1pq` anahtarları desteklenir. Klasik `age1...` (X25519), SSH, parola ve eklenti anahtarları kullanılamaz.
- `$DEGISKEN` genişletilmez, olduğu gibi kalır.
- Değişken silme ve alıcı listesini değiştirme için ayrı komut yoktur. direnv gibi klasöre girince otomatik yükleme de yoktur.
- `.env` dosyasını silmek diskteki blokların üzerine yazmaz. Yedeklerde, dosya sistemi anlık görüntülerinde veya git geçmişinde eski kopyalar kalabilir.
- Değerler bellekte silinmez. Takas alanına veya çekirdek dökümüne düşebilir.
- Komutun ortamını aynı kullanıcının diğer süreçleri ve root okuyabilir. Komut da değişkenleri kendi alt süreçlerine aktarır.
- age dosyayı kimin yazdığını kanıtlamaz. Açık anahtarınızı bilen ve dosyaya yazabilen biri vault'u kendi hazırladığıyla değiştirebilir. Özel anahtar dosyası parolayla korunmaz.
- İşlem tam yazma sırasında öldürülürse klasörde `.coffer-vault-*.tmp` adlı şifreli bir artık dosya kalabilir, silinmesi güvenlidir.
- Açık metin en çok 1 MiB olabilir. İstemden tek satır girilebilir, çok satırlı değer stdin'den verilir ve sondaki tek satır sonu atılır.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```
