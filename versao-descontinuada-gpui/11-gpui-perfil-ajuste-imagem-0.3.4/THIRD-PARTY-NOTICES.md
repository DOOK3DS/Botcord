# Avisos de terceiros

Este arquivo identifica dependências e projetos de referência importantes para esta distribuição. Cada pacote Cargo também acompanha seus arquivos de licença/aviso; preserve esses avisos ao redistribuir binários e código.

## GPUI — `gpui-pre` / `gpui-pre-platform` 0.3.12

O Botcord utiliza os snapshots publicados de GPUI, originalmente desenvolvidos pela Zed Industries, sob a licença **Apache-2.0** (incluindo os avisos upstream que acompanham os crates). GPUI é o renderer nativo acelerado por GPU desta aplicação.

- [`gpui-pre`](https://crates.io/crates/gpui-pre)
- [`gpui-pre-platform`](https://crates.io/crates/gpui-pre-platform)
- [Projeto Zed](https://github.com/zed-industries/zed)
- [Licença Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0)

## GPUI Component / Base 0.10.0

O Botcord utiliza `gpui-component` e `gpui-base` para controles e infraestrutura da interface. Consulte o manifesto/licença incluídos em cada crate e mantenha os avisos correspondentes na redistribuição.

- [`gpui-component`](https://crates.io/crates/gpui-component)
- [`gpui-base`](https://crates.io/crates/gpui-base)
- [Documentação GPUI Kit](https://gpui-kit.com/)

## gpui-kit-assets 0.10.0 — Apache-2.0 e ícones Lucide (ISC)

O Botcord usa `gpui-kit-assets` como fonte de ícones de reserva para os componentes do `gpui-component`
(por exemplo, o botão de mostrar/ocultar token). O pacote tem licença **Apache-2.0**; os ícones Lucide que ele
contém estão sob a licença **ISC**, com o texto em `LICENSE-LUCIDE` dentro do pacote.

- [`gpui-kit-assets`](https://crates.io/crates/gpui-kit-assets)
- [Lucide](https://lucide.dev/)

Os ícones principais da interface (servidores, canais, microfone, fone, engrenagem, etc.) são SVGs próprios do
Botcord, derivados dos caminhos do design aprovado do WebView (`ui/web/app.js`), sem cópia de arquivos de terceiros.

## Sonora 0.3.x — BSD-3-Clause

O Botcord usa [`sonora`](https://crates.io/crates/sonora), uma implementação Rust do pipeline de processamento de áudio WebRTC (AEC3, supressão de ruído, AGC2 e filtro passa-altas). Preserve o arquivo LICENSE e os avisos de copyright distribuídos com a dependência.

Copyright (c) 2011, The WebRTC Project Authors. All rights reserved.
Copyright (c) 2016, Arun Raghavan and contributors. All rights reserved.
Copyright (c) 2026, dignifiedquire. All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
3. Neither the name of Google nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## nnnoiseless 0.5.2 — BSD-3-Clause

O Botcord usa [`nnnoiseless`](https://crates.io/crates/nnnoiseless), uma implementação Rust do RNNoise para redução adicional de ruído por rede neural recorrente. Preserve a licença BSD-3-Clause e os avisos de autoria incluídos com o crate.

## flate2 1.1.x — MIT OR Apache-2.0

O Botcord usa [`flate2`](https://crates.io/crates/flate2) para descomprimir o transporte `zlib-stream` do Gateway. Os textos completos de licença e avisos acompanham o crate no registro do Cargo.

## Project Phoenix — GPUI e padrões de áudio adaptados (MIT OR Apache-2.0)

O [Project Phoenix](https://github.com/RoxasYTB/project-phoenix) é distribuído sob licença dual MIT ou Apache-2.0. O Botcord usa GPUI e adaptou partes do desenho de processamento de áudio do Phoenix, em especial o canal limitado de referência render, o alinhamento de quadros e a separação de estágios AEC/NS/RNNoise/AGC. Os arquivos `src/audio.rs` e `src/audio_processing.rs` contêm avisos de modificação. Cópias integrais das duas licenças estão em `LICENSES/PROJECT-PHOENIX-MIT.txt` e `LICENSES/PROJECT-PHOENIX-APACHE-2.0.txt`.

O Botcord **não incorpora o crate `phoenix-api` nem os fluxos de autenticação de conta de usuário**. O back-end REST/Gateway continua sendo o nosso e utiliza exclusivamente tokens oficiais de bot. A UI GPUI atual é uma implementação Botcord com referências de composição/navegação; a revisão v15.1 também adapta padrões de layout e rolagem observados em `ui/chat.rs`, `ui/sidebar.rs` e `app.rs`. Nenhum código de backend ou endpoint de conta de usuário foi copiado; ela ainda não é um port integral de todas as telas ou módulos do Phoenix. O projeto não é afiliado nem endossado pelo Project Phoenix.

## Discord e GIPHY

Botcord não é afiliado, patrocinado nem endossado pelo Discord ou pelo GIPHY. Marcas, nomes e APIs pertencem aos seus respectivos titulares. A integração GIPHY deve seguir as condições de atribuição e uso da chave da plataforma do usuário.

## Cliente HTTP GPUI de mídia

`src/cdn_http.rs` adapta o padrão CdnHttpClient visto no Project Phoenix, com implementação própria Botcord e allowlist limitada a hosts HTTPS de mídia do Discord e GIPHY. Não carrega token do bot, cookies nem cabeçalhos de Authorization. A atribuição e as licenças MIT/Apache-2.0 do código de referência estão em `LICENSES/`.
