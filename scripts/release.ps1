# Run from Windows PowerShell or PowerShell 7. Only the signed APK goes in dist.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if (!$env:ANDROID_HOME) { $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk" }
    if (!$env:JAVA_HOME -and (Test-Path "C:\Program Files\Android\Android Studio\jbr")) {
        $env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
    }
    $java = Join-Path $env:JAVA_HOME "bin\java.exe"
    $keytool = Join-Path $env:JAVA_HOME "bin\keytool.exe"
    $tools = Join-Path $env:ANDROID_HOME "build-tools\36.0.0"
    $signer = Join-Path $tools "lib\apksigner.jar"
    foreach ($path in $java,$keytool,$signer) {
        if (!(Test-Path -LiteralPath $path)) { throw "Missing $path" }
    }

    & cargo test --locked
    if ($LASTEXITCODE) { throw 'Rust tests failed' }
    & .\gradlew.bat :app:assembleRelease --console=plain
    if ($LASTEXITCODE) { throw 'Gradle build failed' }
    $inputApk = 'app\build\outputs\apk\release\app-release-unsigned.apk'
    if (!(Test-Path $inputApk)) { throw "Missing $inputApk" }
    New-Item -ItemType Directory -Force -Path '.signing','dist' | Out-Null
    $store = '.signing\lifedays.p12'
    $password = '.signing\password.dpapi'
    if (!(Test-Path $store) -and !(Test-Path $password)) {
        $random = [byte[]]::new(32)
        $generator = [Security.Cryptography.RandomNumberGenerator]::Create()
        $generator.GetBytes($random)
        $generator.Dispose()
        $protected = ConvertTo-SecureString ([Convert]::ToBase64String($random)) -AsPlainText -Force
        ConvertFrom-SecureString $protected | Set-Content -Encoding Ascii -LiteralPath $password
    }
    # DPAPI restricts password recovery to this Windows profile.
    $secret = ConvertTo-SecureString (Get-Content -LiteralPath $password | Select-Object -First 1)
    $env:LIFEDAYS_STORE_PASS = [Net.NetworkCredential]::new('', $secret).Password
    if (!(Test-Path $store)) {
        & $keytool -genkeypair -keystore $store -storetype PKCS12 -alias lifedays -dname 'CN=LifeDays Android' -keyalg RSA -keysize 3072 -validity 36500 -storepass:env LIFEDAYS_STORE_PASS
        if ($LASTEXITCODE) { throw 'Key generation failed' }
    }
    $out = 'dist\LifeDays.apk'
    & $java -jar $signer sign --ks $store --ks-key-alias lifedays --ks-pass env:LIFEDAYS_STORE_PASS --v4-signing-enabled false --out $out $inputApk
    if ($LASTEXITCODE) { throw 'Signing failed' }
    & $java -jar $signer verify --verbose $out
    if ($LASTEXITCODE) { throw 'Verification failed' }
    & "$tools\zipalign.exe" -c -P 16 4 $out
    if ($LASTEXITCODE) { throw 'APK alignment failed' }
    Get-Item -LiteralPath $out | Select-Object FullName, Length
} finally {
    $env:LIFEDAYS_STORE_PASS = $null
    Pop-Location
}
