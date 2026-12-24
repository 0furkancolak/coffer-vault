# coffer-vault

`.env` dosyasını [age](https://age-encryption.org) ile şifreli saklayan küçük bir komut satırı aracı. Değişkenler diske açık yazılmadan tek bir komuta verilir. direnv ile age'in birlikte yaptığı işin sade hâlidir.

- Dosyayı bir veya daha çok açık anahtara şifreler.
- Değişkenleri, dosyayı diske açmadan değiştirir, siler, yeniden adlandırır veya başka bir `.env` dosyasından alır.
- Değişken adlarını listeler ve `.env.example` ile karşılaştırır, değerleri göstermez.
- Değişkenlerin tamamını veya seçilenleri yalnızca çalıştırılan komuta verir.
- Özel anahtar dosyasını istenirse parolayla korur.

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
| `init --passphrase` | Aynısını yapar, dosyayı terminalden sorulan parolayla korur. |
| `protect` | Var olan anahtar dosyasına parola koyar veya parolasını değiştirir. |
| `public-key` | Açık anahtarı yazdırır. |
| `encrypt [KAYNAK]` | Kaynağı (varsayılan `.env`) şifreler. Var olan vault yalnızca `--force` ile değişir. |
| `rekey -r ANAHTAR` | Var olan vault'u yeni alıcı listesine şifreler. |
| `set AD` | Değişkeni değiştirir, yoksa sona ekler. Değer gizli istemden veya stdin'den okunur. Boş girdi reddedilir, bilerek boş değer için `--empty` kullanılır. |
| `unset AD` | Değişkeni ve aynı satırdaki yorumu siler. |
| `rename ESKI YENI` | Adı değiştirir. Değer, sıra ve yorumlar aynı kalır. Yeni ad zaten varsa hata verir. |
| `merge KAYNAK` | Kaynaktaki yeni ve değişen değişkenleri vault'a alır, sonra kaynağı siler. |
| `list` | Adları dosyadaki sırayla yazdırır. |
| `check [DOSYA]` | Vault'taki adları bir dosyayla (varsayılan `.env.example`) karşılaştırır. |
| `run -- KOMUT` | Komutu, vault'taki değişkenler ortamına eklenmiş olarak çalıştırır. `--only AD1,AD2` ile yalnızca seçilenler verilir. |

Vault yolu `--file` ile (varsayılan `.env.age`), özel anahtar yolu `--identity` veya `COFFER_VAULT_IDENTITY` ile seçilebilir.

### Başka bir `.env` dosyasından almak

```console
$ coffer-vault merge .env
added NEW
changed PORT
Merged into .env.age: 1 added, 1 changed.
Deleted plaintext .env.
```

Aynı adlı değişkende kaynaktaki değer geçerli olur. Vault'taki diğer değişkenler, yorumlar ve alıcılar aynı kalır. Kaynaktaki yorumlar alınmaz ve kaynakla birlikte silinir. Kaynağın kalması için `--keep-source` eklenebilir.

### Adları denetlemek

```console
$ coffer-vault check
missing SENTRY_DSN
extra PORT
1 names are missing from the vault, 1 are extra.
```

`missing` örnek dosyada olup vault'ta olmayan, `extra` ise yalnızca vault'ta olan addır. Çıkış kodu adlar aynıysa 0, farklıysa 3, denetim yapılamadıysa 1, kullanım hatasında 2 olur. Bu yüzden pre-commit veya CI adımı olarak kullanılabilir. Vault'u açmak gerektiği için çalıştığı yerde bir özel anahtar bulunmalıdır.

### Parolayla korunan anahtar

`init --passphrase` ile oluşturulan veya `protect` ile korunan anahtarın parolası, vault'u açan her komutta bir kez sorulur. Parola yalnızca terminalden okunur, bu yüzden `echo değer | coffer-vault set AD` gibi borularda da çalışır. Terminal yoksa (cron, CI) komut bunu söyleyerek hata verir, orada parolasız ayrı bir anahtar kullanılabilir. Parola unutulursa anahtar kurtarılamaz.

### Birden çok kişi

Açık anahtarlar yaklaşık 2000 karakter olduğu için dosyadan okumak rahattır. `-r` verildiğinde yalnızca sayılan anahtarlar kullanılır, bu yüzden kendi anahtarınızı da eklemeniz gerekir:

```sh
coffer-vault init > ben.pub
coffer-vault encrypt -r "$(cat ben.pub)" -r "$(cat ayse.pub)"
```

Anahtarı önceden oluşturduysanız açık anahtarınız `coffer-vault public-key > ben.pub` ile alınabilir.

Alıcı listesi sonradan `rekey` ile değiştirilebilir. Yeni liste eskisinin yerine geçer, içerik aynı kalır:

```sh
coffer-vault rekey -r "$(cat ben.pub)" -r "$(cat ayse.pub)" -r "$(cat can.pub)"
```

Yeni listede eksik kalan biri varsa komut hata verir. Birini bilerek çıkarmak için `--drop-recipients` eklenir. Kendi anahtarınızı listeden çıkaramazsınız. Komut başarısız olursa eski vault olduğu gibi kalır.

## Nasıl çalışır

**Şifreleme.** Tamamı `age` crate'indedir, bu projede kriptografik kod yoktur. age'in hibrit (kuantum sonrası) `age1pq` anahtarları kullanılır. Vault sıradan bir age dosyasıdır ve `age -d` ile açılabilir (age 1.3.2 ile denendi). age, bir dosyanın kimlere şifrelendiğini göstermez. `set` herkese yeniden şifreleyebilsin diye alıcı listesi şifreli metnin ilk satırında yorum olarak durur.

**Yazma.** Yeni içerik aynı klasörde geçici dosyaya yazılır, diske işlenir ve eskisinin yerine taşınır. İşlem yarıda kesilirse eski vault olduğu gibi kalır. Geçici dosyada da yalnızca şifreli metin bulunur. Yeni vault 0600 izniyle oluşur, var olan vault'un izinleri düzenlemede korunur. Eşzamanlı düzenlemeler klasör kilidiyle sıraya girer, kilit 10 saniyede alınamazsa hata verilir.

**Açık dosyanın silinmesi.** `encrypt`, `.env` dosyasını silmeden önce şifreli metni sizin anahtarınızla açar ve içeriğin aynı olduğunu doğrular. Açamıyorsa hiçbir şeyi değiştirmez. Kaynak, kilit alındıktan sonra okunur ve silinmeden hemen önce yeniden karşılaştırılır. Arada değiştiyse silinmez ve hata verilir.

**Vault'un değiştirilmesi.** `encrypt --force`, değişken içermeyen bir kaynağı var olan vault'un yerine yazmaz. Eski alıcılardan biri erişimini kaybedecekse de durur, `--drop-recipients` ile onay ister.

**Parola.** Anahtar dosyası age'in kendi parola biçimiyle (scrypt) şifrelenir, `age` komutu da bu dosyayı kullanabilir (age 1.3.2 ile denendi). `protect`, eski dosyanın yerine yazmadan önce yeni dosyanın aynı parolayla açıldığını doğrular.

**`run`.** coffer-vault kendini komutla değiştirir (`exec`). Arada bekleyen ikinci bir süreç kalmaz, sinyaller ve çıkış kodu doğrudan komuta aittir. Komut bulunamazsa 127, çalıştırılamazsa 126 döner. Aynı adlı değişken ortamda da varsa vault'taki değer geçerli olur. `--only` yalnızca vault'tan verilenleri sınırlar, kabuğunuzda zaten tanımlı olan değişkenleri kaldırmaz. Listede vault'ta olmayan bir ad varsa komut başlatılmaz.

**Değerlerin gizliliği.** Değer hiçbir komutta argüman olarak alınmaz. Hata iletileri satır numarasını ve sorunun türünü söyler, satırın içeriğini tekrarlamaz. Fazladan argüman, geçersiz ad veya var olmayan kaynak dosya hatasında yazdığınız metin gösterilmez. `--file` ve `--identity` ile verilen yollar ise hata iletilerinde görünür.

### `.env` biçimi

- `AD=değer`, isteğe bağlı `export` ön eki ve `=` çevresinde boşluk kabul edilir.
- `#` satır başında veya boşluktan sonra yorum başlatır. `RENK=#fff` değerini korur.
- Tek tırnak içi olduğu gibi okunur. Çift tırnakta `\n`, `\r`, `\t`, `\\`, `\"`, `\$` ve `` \` `` çözülür. İki tür de birden çok satıra yayılabilir.
- Eşittir işareti olmayan satır, geçersiz ad, kapanmayan tırnak, tırnaktan sonra gelen metin ve tekrar eden ad, satır numarasıyla reddedilir.

## Sınırlar

- **macOS'ta çalıştırılması denenmedi.** Linux'ta geliştirildi ve test edildi. `aarch64-apple-darwin` hedefi için yalnızca `cargo clippy` geçti. macOS'a özgü kod yoktur. Windows desteklenmez.
- Yalnızca `age1pq` anahtarları desteklenir. Klasik `age1...` (X25519), SSH ve eklenti anahtarları kullanılamaz.
- `$DEGISKEN` genişletilmez, olduğu gibi kalır.
- direnv gibi klasöre girince otomatik yükleme yoktur.
- `.env` dosyasını silmek diskteki blokların üzerine yazmaz. Yedeklerde, dosya sistemi anlık görüntülerinde veya git geçmişinde eski kopyalar kalabilir.
- `.env` dosyasının ikinci bir sabit bağı (hard link) varsa o kopya açık metin olarak kalır.
- `.env`, son karşılaştırma ile silme arasındaki çok kısa anda değişirse o değişiklik kaybolabilir.
- `rekey` ile çıkarılan kişi, vault'un elindeki eski kopyalarını açmaya devam eder. Gizli değerlerin de değiştirilmesi gerekir.
- `protect` eski, korumasız dosyanın disk bloklarının üzerine yazmaz. Yedekteki eski kopyalar da korumasız kalır.
- Parolayı kaldıran bir komut yoktur, `age -d` ile açılabilir.
- Değerler ve parola bellekte silinmez. Takas alanına veya çekirdek dökümüne düşebilir.
- Komutun ortamını aynı kullanıcının diğer süreçleri ve root okuyabilir. Komut da değişkenleri kendi alt süreçlerine aktarır.
- age dosyayı kimin yazdığını kanıtlamaz. Açık anahtarınızı bilen ve dosyaya yazabilen biri vault'u kendi hazırladığıyla değiştirebilir. Özel anahtar dosyası siz parola koymadıkça açık durur.
- İşlem tam yazma sırasında öldürülürse klasörde `.coffer-vault-*.tmp` adlı şifreli bir artık dosya kalabilir, silinmesi güvenlidir. Parolasız `init` öldürülürse anahtar klasöründeki artıkta henüz kullanılmamış anahtar açık durur, onun da silinmesi gerekir.
- Açık metin en çok 1 MiB olabilir. İstemden tek satır girilebilir, çok satırlı değer stdin'den verilir ve sondaki tek satır sonu atılır.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```
