<p align="center"><img src="assets/logo/logo.svg" width="160" alt="coffer-vault logosu"></p>

# coffer-vault

[English](README.en.md)

`.env` dosyasını [age](https://age-encryption.org) ile şifreli saklayan küçük bir komut satırı aracı. Değişkenler diske açık yazılmadan tek bir komuta verilir. direnv ile age'in birlikte yaptığı işin sade hâlidir.

- Dosyayı bir veya daha çok açık anahtara şifreler.
- Değişkenleri, dosyayı diske açmadan değiştirir, siler, yeniden adlandırır veya başka bir `.env` dosyasından alır.
- Değişken adlarını listeler ve `.env.example` ile karşılaştırır, değerleri göstermez.
- Değişkenlerin tamamını veya seçilenleri yalnızca çalıştırılan komuta verir.
- Özel anahtar dosyasını istenirse parolayla korur.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile. Mac paketi Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install 0furkancolak/tap/coffer-vault
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install coffer-vault
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/coffer-vault/releases/latest): Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

**Paketten.** [Sürümler](https://github.com/0furkancolak/coffer-vault/releases) sayfasında Mac (Apple Silicon ve Intel) ve Windows (x86_64) için `.zip`, x86_64 Linux (glibc 2.35 veya yenisi) için `.tar.gz` bulunur. Paketi açıp içindeki programı `PATH` üzerindeki bir klasöre koyabilirsiniz:

```sh
tar xzf coffer-vault-*-x86_64-unknown-linux-gnu.tar.gz    # Mac'te: unzip coffer-vault-*-apple-darwin.zip
sudo mkdir -p /usr/local/bin    # yeni bir Mac'te bu klasör olmayabilir
sudo install coffer-vault-*/coffer-vault /usr/local/bin/
```

Paketin bozulmadığı, aynı sayfadaki `SHA256SUMS` dosyasıyla denetlenebilir. Mac paketi imzalı ve Apple onaylıdır. Windows paketi imzasızdır; elle indirilirse Windows ilk açılışta uyarır.

**Kaynaktan.** Rust 1.89 veya daha yenisi gerekir. Diğer Linux mimarileri için bu yol kullanılabilir:

```sh
cargo install --locked --git https://github.com/0furkancolak/coffer-vault
```

## Çalıştırma

```console
$ coffer-vault init
Private key written to /home/user/.config/coffer-vault/identity.txt. Public key:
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
| `init` | Özel anahtar dosyası oluşturur (izin 0600, Windows'ta yalnızca size erişim), açık anahtarı yazdırır. Var olan anahtarın üzerine yazmaz. |
| `init --passphrase` | Aynısını yapar, dosyayı terminalden sorulan parolayla korur. |
| `protect` | Var olan anahtar dosyasına parola koyar veya parolasını değiştirir. |
| `public-key` | Açık anahtarı yazdırır. |
| `encrypt [KAYNAK]` | Kaynağı (varsayılan `.env`) şifreler. Var olan vault yalnızca `--force` ile değişir. |
| `rekey -r ANAHTAR` | Var olan vault'u yeni alıcı listesine şifreler. |
| `recipients` | Vault'u açabilen açık anahtarları yazdırır. |
| `add-recipient ANAHTAR` | Vault'u açabilenlere anahtar ekler. |
| `remove-recipient ANAHTAR` | Anahtarı çıkarır. Kendi anahtarınız çıkarılamaz. |
| `set AD` | Değişkeni değiştirir, yoksa sona ekler. Değer gizli istemden veya stdin'den okunur. Boş girdi reddedilir, bilerek boş değer için `--empty` kullanılır. |
| `set AD --also AD2` | Birden çok değişkeni terminalde sırayla sorar, hepsini tek yazmada kaydeder. |
| `set AD --from-file YOL` | Değeri dosyadan okur. Dosyayı silmez, açık metin olarak kaldığını hatırlatır. |
| `generate AD` | Rastgele değer üretip saklar, göstermez. `--length` 8 ile 1024 arasıdır (varsayılan 32). `--alphabet` için `alphanumeric` (varsayılan), `hex`, `url-safe` veya `symbols` seçilebilir. Var olan ad yalnızca `--replace` ile değişir. |
| `unset AD` | Değişkeni ve aynı satırdaki yorumu siler. |
| `rename ESKI YENI` | Adı değiştirir. Değer, sıra ve yorumlar aynı kalır. Yeni ad zaten varsa hata verir. |
| `merge KAYNAK` | Kaynaktaki yeni ve değişen değişkenleri vault'a alır, sonra kaynağı siler. |
| `list` | Adları dosyadaki sırayla yazdırır. `--json` ile son değişiklik zamanını da verir. |
| `browse` | Adları tam ekran listede gösterir. Aranabilir, değiştirilebilir, silinebilir. |
| `envs` | Klasörde vault'u olan ortamları listeler. |
| `diff DİĞER` | Vault'u başka bir vault veya `.env` dosyasıyla karşılaştırır. |
| `check [DOSYA]` | Vault'taki adları bir dosyayla (varsayılan `.env.example`) karşılaştırır. |
| `run -- KOMUT` | Komutu, vault'taki değişkenler ortamına eklenmiş olarak çalıştırır. `--only AD1,AD2` ile yalnızca seçilenler verilir. `--require AD1,AD2` bunlardan biri yoksa veya boşsa komutu başlatmaz. |
| `doctor` | Sık yapılan hataları arar. |
| `textconv DOSYA` | `git diff` için vault'taki adları yazdırır. |
| `completions KABUK` | Kabuk tamamlama betiği yazdırır (`bash`, `zsh`, `fish` ve diğerleri). |

Vault yolu `--file` ile (varsayılan `.env.age`), özel anahtar yolu `--identity` veya `COFFER_VAULT_IDENTITY` ile seçilebilir.

### Ortamlar

`--env prod`, `.env.prod.age` dosyasını seçer. `encrypt` de bu durumda varsayılan olarak `.env.prod` dosyasını okur. Ortam adında harf, rakam, `-` ve `_` kullanılabilir.

```console
$ coffer-vault --env prod encrypt
Encrypted 2 variables to .env.prod.age for 1 recipients.
Deleted plaintext .env.prod.

$ coffer-vault envs
(default)
prod

$ coffer-vault diff prod
different DB_URL
same PORT
extra DEBUG
missing SENTRY_DSN
```

`missing` yalnızca diğer tarafta, `extra` yalnızca seçili vault'ta olan addır. Değer yazdırılmaz. Çıkış kodu aynıysa 0, farklıysa 3 olur. Düz ad ortam olarak okunur, dosya için `./ad` gibi bir yol verilebilir.

Vault'lar `run` ile üst üste konabilir. Aynı ad birden çok yerde varsa en son yazılan `--overlay` geçerli olur, vault'taki değerler de kabuğunuzdakilerin önüne geçer. Örnekte önce `.env.age`, sonra `.env.prod.age` okunur:

```sh
coffer-vault run --overlay prod --require DB_URL,PORT -- ./sunucu
```

`--only` ve `--require`, bütün katmanlar birleştikten sonra uygulanır.

### Tam ekran liste

`coffer-vault browse` adları ve son değişiklik zamanlarını gösterir. Ok tuşları veya `j`/`k` ile gezilir, `/` arar, `s` değeri değiştirir, `n` yeni değişken ekler, `r` adı değiştirir, `d` sorduktan sonra siler, `q` çıkar. Ne değer ne de uzunluğu gösterilir.

### git ile

`git diff` şifreli dosyada anlamlı bir şey gösteremez. Aşağıdaki ayarla yalnızca eklenen ve silinen adlar görünür. Program bu ayarı kendisi yapmaz:

```sh
echo '*.age diff=coffer-vault' >> .gitattributes
git config diff.coffer-vault.textconv "coffer-vault textconv"
```

`coffer-vault doctor` şunlara bakar: anahtar ve vault açılıyor mu, açık `.env` git'te izleniyor mu veya geçmişte var mı, git tarafından yok sayılıyor mu, diskte açık veya yarım kalmış dosya var mı. Sorun bulursa 3 ile çıkar, hiçbir şeyi değiştirmez.

### Kabuk tamamlama

```sh
coffer-vault completions zsh > ~/.zfunc/_coffer-vault   # ~/.zfunc, fpath içinde olmalıdır
eval "$(coffer-vault completions bash)"                 # macOS'taki bash 3.2 ile de çalışır
```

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

Var olan vault'a biri `coffer-vault add-recipient "$(cat can.pub)"` ile eklenir, `remove-recipient` ile çıkarılır. Listenin tamamı `rekey` ile de değiştirilebilir. Yeni liste eskisinin yerine geçer, içerik aynı kalır:

```sh
coffer-vault rekey -r "$(cat ben.pub)" -r "$(cat ayse.pub)" -r "$(cat can.pub)"
```

Yeni listede eksik kalan biri varsa komut hata verir. Birini bilerek çıkarmak için `--drop-recipients` eklenir. Kendi anahtarınızı listeden çıkaramazsınız. Komut başarısız olursa eski vault olduğu gibi kalır.

## Nasıl çalışır

**Şifreleme.** Tamamı `age` crate'indedir, bu projede kriptografik kod yoktur. `init`, age'in hibrit (kuantum sonrası) `age1pq` anahtarlarını oluşturur. Elinizdeki klasik `age1...` (X25519) anahtarları da kullanılabilir. Vault sıradan bir age dosyasıdır ve `age -d` ile açılabilir (Linux'ta age 1.3.2, macOS'ta age 1.3.1 ile denendi). age, bir dosyanın kimlere şifrelendiğini göstermez. `set` herkese yeniden şifreleyebilsin diye alıcı listesi şifreli metnin ilk satırında yorum olarak durur.

**Değişiklik zamanı.** Değişkenlerin son değişiklik zamanı ikinci satırda, yine şifreli metnin içinde durur. `list --json` bunu `changed_at` alanında Unix saniyesi olarak verir, bilinmiyorsa `null` yazar. Yayından önceki sürümlerle yazılmış vault'lar açılır, zamanları ilk değişikliğe kadar `null` kalır. Adı değişen değişken de değişmiş sayılır.

**Rastgele değer.** `generate` işletim sisteminin rastgele sayı üretecini kullanır ve her karakteri eşit olasılıkla seçer.

**Yazma.** Yeni içerik aynı klasörde geçici dosyaya yazılır, diske işlenir ve eskisinin yerine taşınır. İşlem yarıda kesilirse eski vault olduğu gibi kalır. Geçici dosyada da yalnızca şifreli metin bulunur. Yeni vault 0600 izniyle oluşur, Windows'ta erişim listesinde yalnızca siz olursunuz. Var olan vault'un izinleri düzenlemede korunur. Eşzamanlı düzenlemeler klasör kilidiyle sıraya girer (Windows'ta iş bitince silinen `.coffer-vault.lock` dosyasıyla), kilit 10 saniyede alınamazsa hata verilir.

**Açık dosyanın silinmesi.** `encrypt`, `.env` dosyasını silmeden önce şifreli metni sizin anahtarınızla açar ve içeriğin aynı olduğunu doğrular. Açamıyorsa hiçbir şeyi değiştirmez. Kaynak, kilit alındıktan sonra okunur ve silinmeden hemen önce yeniden karşılaştırılır. Arada değiştiyse silinmez ve hata verilir.

**Vault'un değiştirilmesi.** `encrypt --force`, değişken içermeyen bir kaynağı var olan vault'un yerine yazmaz. Eski alıcılardan biri erişimini kaybedecekse de durur, `--drop-recipients` ile onay ister.

**Parola.** Anahtar dosyası age'in kendi parola biçimiyle (scrypt) şifrelenir, `age` komutu da bu dosyayı kullanabilir (age 1.3.2 ile denendi). `protect`, eski dosyanın yerine yazmadan önce yeni dosyanın aynı parolayla açıldığını doğrular.

**`run`.** coffer-vault kendini komutla değiştirir (`exec`). Arada bekleyen ikinci bir süreç kalmaz, sinyaller ve çıkış kodu doğrudan komuta aittir. Komut bulunamazsa 127, çalıştırılamazsa 126 döner. Aynı adlı değişken ortamda da varsa vault'taki değer geçerli olur. `--only` yalnızca vault'tan verilenleri sınırlar, kabuğunuzda zaten tanımlı olan değişkenleri kaldırmaz. Listede vault'ta olmayan bir ad varsa komut başlatılmaz.

Windows'ta bir süreç başka bir komuta dönüşemez. Orada coffer-vault komut bitene kadar bekler ve çıkış kodunu aktarır. Ctrl+C komuta gider, coffer-vault kapatılırsa komut da kapanır. Beklerken anahtarı ve değerleri tutmaz: geri verdiği belleğin üzerine sıfır yazar. `npm` gibi `.cmd` dosyaları da adıyla bulunur.

**Değerlerin gizliliği.** Değer hiçbir komutta argüman olarak alınmaz. Hata iletileri satır numarasını ve sorunun türünü söyler, satırın içeriğini tekrarlamaz. Fazladan argüman, geçersiz ad veya var olmayan kaynak dosya hatasında yazdığınız metin gösterilmez. `--file` ve `--identity` ile verilen yollar, `--env` ve `--overlay` ile verilen adlar ise hata iletilerinde görünür.

### `.env` biçimi

- `AD=değer`, isteğe bağlı `export` ön eki ve `=` çevresinde boşluk kabul edilir.
- `#` satır başında veya boşluktan sonra yorum başlatır. `RENK=#fff` değerini korur.
- Tek tırnak içi olduğu gibi okunur. Çift tırnakta `\n`, `\r`, `\t`, `\\`, `\"`, `\$` ve `` \` `` çözülür. İki tür de birden çok satıra yayılabilir.
- Eşittir işareti olmayan satır, geçersiz ad, kapanmayan tırnak, tırnaktan sonra gelen metin ve tekrar eden ad, satır numarasıyla reddedilir.

## Sınırlar

- Linux'ta geliştirildi. macOS 27.3, Apple M4 üzerinde testler ve buradaki komutların çoğu çalıştırıldı, gizli istemler ve `browse` sözde terminalde (pseudo terminal) denendi. macOS'ta denenmeyenler: hazır paketten kurulum, çekirdek dökümü, elektrik kesilirken yazma. macOS'a özgü kod yoktur, Keychain kullanılmaz. Mac paketinin Intel bölümü Rosetta ile denendi, gerçek bir Intel Mac'te denenmedi.
- **Windows'ta elle kullanılmadı.** Testler GitHub'ın Windows Server 2022 makinesinde koşar, gizli istemler ve `browse` orada sözde konsolda (pseudo console) denenir. Elektrik kesilirken yazma denenmedi.
- Windows'ta anahtar dosyasını sizden başkası açabiliyorsa program onu kullanmaz ve düzeltecek `icacls` komutunu yazar. SYSTEM ve Administrators sayılmaz, çünkü onlar zaten her dosyayı okuyabilir. FAT ve exFAT diskler erişim listesi tutmaz, anahtar orada kullanılamaz.
- Windows ortam değişkenlerinde büyük ve küçük harfi ayırmaz. Adları yalnızca bununla ayrılan iki değişkenden biri komuta ulaşır.
- Windows konsolu neyin yapıştırıldığını söylemez. `browse`, art arda çok hızlı gelen tuşları yapıştırma sayar. Uzak masaüstü gibi yavaş bir bağlantıda bu yanılabilir, çok satırlı değer için `--from-file` daha güvenlidir.
- Windows için PowerShell tamamlama betiği yoktur.
- macOS'ta exFAT biçimli diskte `init` ve `encrypt` yeni dosya oluşturamaz, "Operation not supported" hatası verir ve `.env` yerinde kalır. Var olan vault orada düzenlenebilir. exFAT dosya izinlerini de tutmaz, bu yüzden APFS önerilir.
- Klasik `age1...` anahtarı kullanılabilir ama oluşturulmaz, bunun için `age-keygen` gerekir. age izin vermediği için klasik ve `age1pq` anahtarları aynı vault'ta birlikte bulunamaz. SSH ve eklenti anahtarları kullanılamaz.
- Değerleri `$EDITOR` ile topluca düzenleme yoktur, çünkü bunun için diske açık metin yazmak gerekir.
- `git diff` yalnızca adları gösterir, değeri değişen değişken fark olarak görünmez. Anahtar parolalıysa git her sürüm için parolayı yeniden sorar. Vault açılamıyorsa bunu söyleyen tek satır görünür.
- Gizli `set` istemi ve parola istemleri tek satır alır. Çok satırlı metin yapıştırılırsa hiçbir şey saklanmaz, kalan satırlar kabuğa düşmeden atılır ve hata verilir. Yapıştırmanın bittiği 0,1 saniyelik sessizlikten anlaşılır. Çok yavaş bir bağlantıda daha geç gelen satırlar yine kabuğa düşebilir. Çok satırlı değer için `--from-file` veya boru kullanılabilir.
- `browse` içinde Enter değeri bitirir, çok satırlı değer yalnızca yapıştırılarak girilebilir. Satır sonları `\n` olarak saklanır, sondaki tek satır sonu atılır. Bu, terminalin yapıştırmayı ayrıca bildirmesine (bracketed paste) bağlıdır. Bildirmeyen terminalde ilk satır sonu Enter sayılır. Program `browse` içinde veya gizli bir istemde `kill` ile öldürülürse terminal bozuk kalabilir, `reset` düzeltir. Ctrl+C terminali bozmaz.
- `doctor` git geçmişinde açık `.env` bulursa haber verir ama geçmişi temizlemez. Sızmış değerlerin değiştirilmesi gerekir.
- Değişken yayından önceki bir sürümle değiştirilirse değişiklik zamanı güncellenmez.
- `$DEGISKEN` genişletilmez, olduğu gibi kalır.
- direnv gibi klasöre girince otomatik yükleme yoktur.
- `.env` dosyasını silmek diskteki blokların üzerine yazmaz. Yedeklerde, dosya sistemi anlık görüntülerinde veya git geçmişinde eski kopyalar kalabilir.
- `.env` dosyasının ikinci bir sabit bağı (hard link) varsa o kopya açık metin olarak kalır.
- `.env`, son karşılaştırma ile silme arasındaki çok kısa anda değişirse o değişiklik kaybolabilir.
- `rekey` veya `remove-recipient` ile çıkarılan kişi, vault'un elindeki eski kopyalarını açmaya devam eder. Gizli değerlerin de değiştirilmesi gerekir.
- `protect` eski, korumasız dosyanın disk bloklarının üzerine yazmaz. Yedekteki eski kopyalar da korumasız kalır.
- Parolayı kaldıran bir komut yoktur, `age -d` ile açılabilir.
- macOS ve Linux'ta değerler ve parola bellekte silinmez. Windows'ta program kendi belleğini temizler, yığındaki (stack) kopyalar ve komutu başlatırken Windows'un aldığı ortam kopyası kalabilir. Bellek takas alanına veya çekirdek dökümüne düşebilir.
- Komutun ortamını aynı kullanıcının diğer süreçleri ve root okuyabilir. Komut da değişkenleri kendi alt süreçlerine aktarır.
- age dosyayı kimin yazdığını kanıtlamaz. Açık anahtarınızı bilen ve dosyaya yazabilen biri vault'u kendi hazırladığıyla değiştirebilir. Özel anahtar dosyası siz parola koymadıkça açık durur.
- İşlem tam yazma sırasında öldürülürse klasörde `.coffer-vault-*.tmp` adlı şifreli bir artık dosya kalabilir, silinmesi güvenlidir. Parolasız `init` öldürülürse anahtar klasöründeki artıkta henüz kullanılmamış anahtar açık durur, onun da silinmesi gerekir.
- Açık metin en çok 1 MiB olabilir. Dosyadan ve stdin'den okunan değerin sonundaki tek satır sonu atılır.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Yayın adımları [docs/YAYIN.md](docs/YAYIN.md), değişiklikler [CHANGELOG.md](CHANGELOG.md), güvenlik bildirimi [SECURITY.md](SECURITY.md) dosyasındadır.

## Lisans

[Apache-2.0](LICENSE). Kullanılan kütüphanelerin lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.
