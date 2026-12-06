---
title: Política de Privacidade
description: O que o ConstructCraft e o constructcraft.net coletam (quase nada) e quais serviços o programa contata, e quando.
---

# Política de Privacidade

[English](privacy.md)

*Última atualização: 2 de dezembro de 2026*

Esta política vale para o programa ConstructCraft (`constructcraft`), sua linha de comando (`ccad`, incluindo o servidor MCP), todas as suas edições (os instaladores, o arquivo portátil, os pacotes para Linux e macOS e o pacote da Microsoft Store) e para este site, constructcraft.net.

O ConstructCraft é software livre e de código aberto. Não tem contas de usuário, telemetria, analytics, publicidade nem rastreamento. Seus projetos e arquivos ficam no seu computador: o programa nunca os envia para lugar nenhum. Todo o código-fonte é público no [GitHub](https://github.com/francisreboucas/constructcraft), então qualquer pessoa pode conferir o que esta página diz.

## O que fica no seu computador

O programa guarda estes arquivos no seu perfil de usuário, só no seu computador:

- suas preferências (idioma, tema, arquivos recentes e configurações parecidas);
- cópias de recuperação dos projetos abertos, para recuperar seu trabalho depois de um travamento;
- um registro de falhas (`crash.log`), que ajuda você a relatar um problema, se quiser;
- caches: componentes baixados, arquivos de plugins, dados de modelos compactados.

Nenhum deles é enviado pelo programa. Se você anexar um registro de falhas ou um projeto a um relato de bug, é você quem decide o que compartilhar, e o relato fica público no GitHub.

## Quando o programa acessa a internet

O programa só se conecta à internet nos recursos abaixo, e só aos serviços citados aqui. Toda requisição usa HTTPS e envia o nome e a versão do programa (`ConstructCraft/<versão>`) como User-Agent. Como em qualquer conexão à internet, o serviço contatado vê seu endereço IP; o que ele faz com isso é regido pela política de privacidade dele, indicada abaixo.

| Recurso | Serviço contatado | O que ele recebe | Quando |
|---|---|---|---|
| Verificação de atualizações | GitHub (`api.github.com`, `github.com`) | Um pedido da versão mais recente | Automaticamente no máximo uma vez por dia, o que pode ser desligado nas Preferências; ou quando você escolhe *Verificar atualizações*. Nunca na edição da Microsoft Store, que é atualizada pela Store. |
| Atualizar agora | GitHub (`github.com`) | Baixa a nova versão e suas somas de verificação | Só quando você escolhe *Atualizar agora* |
| Catálogo de plugins | GitHub (`raw.githubusercontent.com`) e os links de download que o catálogo lista | Pedidos da lista de plugins publicados e dos plugins que você instala | Quando você abre a aba *Disponíveis* da janela de Plugins ou instala um plugin |
| Biblioteca de componentes online | 3D CraftHouse (`3dcrafthouse.constructcraft.net`) | Pedidos do catálogo, das miniaturas e dos componentes que você escolhe | Quando você abre ou usa a biblioteca |
| Localização do terreno: mapa | OpenStreetMap (`tile.openstreetmap.org`) | Pedidos das imagens do mapa da área que você vê | Enquanto a janela de Localização do terreno está aberta |
| Localização do terreno: busca de endereço | Nominatim (`nominatim.openstreetmap.org`) | O endereço que você digita, ou as coordenadas do ponto marcado quando você pede o endereço dele, e o idioma da interface | Só quando você busca ou pede o endereço |
| Localização do terreno: elevação | Open-Meteo (`api.open-meteo.com`) | As coordenadas do ponto marcado | Só quando você pede a elevação |
| Localização do terreno: entorno | Overpass API (`overpass-api.de`) | Os limites da área a importar | Só quando você escolhe *Importar entorno* |
| Plugins | Os endereços que cada plugin declara | O que aquele plugin pedir | Só para plugins que declaram a permissão `network`, e só para os endereços listados no manifesto deles |

Políticas de privacidade desses serviços: [GitHub](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement), [OpenStreetMap Foundation](https://osmfoundation.org/wiki/Privacy_Policy) (mapa e Nominatim), [Open-Meteo](https://open-meteo.com/en/terms), [Overpass API](https://overpass-api.de/). O 3D CraftHouse faz parte do projeto ConstructCraft e segue esta política: não tem contas nem rastreamento, e seu servidor web pode manter registros de acesso comuns (endereço IP, horário, arquivo pedido) para funcionamento e segurança.

Plugins são escritos por terceiros. Um plugin que usa a rede pode enviar dados aos endereços que declara; leia a descrição e o código dele antes de instalar. No programa, um plugin só pode usar a rede depois que você liga a permissão de rede dele na janela de Plugins, onde também pode desligá-la. O próprio catálogo de plugins só é baixado do GitHub quando você abre a aba *Disponíveis* ou instala um plugin.

A linha de comando, os scripts e o servidor MCP rodam localmente. O servidor MCP conversa só com o programa que o iniciou, pela entrada e saída padrão, e não abre nenhuma porta de rede. Quando você conecta um assistente de IA a ele, o que esse assistente envia ao seu próprio provedor é regido pela política desse provedor.

## O site

O constructcraft.net é um site estático hospedado no [GitHub Pages](https://docs.github.com/pages/getting-started-with-github-pages/about-github-pages#data-collection). Ele não usa cookies e não tem analytics, publicidade nem scripts de rastreamento.

- O GitHub, que hospeda o site, recebe seu endereço IP e os dados da requisição para servir as páginas e protegê-las, conforme a declaração de privacidade do GitHub.
- As páginas carregam fontes do [Google Fonts](https://developers.google.com/fonts/faq/privacy), então o Google recebe seu endereço IP ao servi-las.
- Os links para GitHub, Discord, Microsoft Store e outros sites levam você a esses serviços, sob as políticas deles.

## Microsoft Store

Se você instala o ConstructCraft pela Microsoft Store, a Microsoft cuida da aquisição, do download, da instalação e das atualizações, e pode coletar dados conforme a [Declaração de Privacidade da Microsoft](https://privacy.microsoft.com/privacystatement). Nós recebemos apenas os relatórios agregados que o Partner Center dá a todo publicador (como número de instalações e resumos de falhas), que não identificam você.

## Crianças

O ConstructCraft não coleta dados pessoais de ninguém, incluindo crianças.

## Seus direitos

Como não coletamos nem guardamos dados pessoais seus, não há nada para acessarmos, corrigirmos ou apagarmos. Sobre dados mantidos pelos serviços acima, fale diretamente com eles. Se tiver uma dúvida sobre esta política, ou achar que o programa envia algo que não deveria, abra uma issue no [GitHub](https://github.com/francisreboucas/constructcraft/issues) ou escreva para francisreboucas@gmail.com.

## Mudanças

Se uma nova versão do programa passar a contatar um novo serviço, esta página será atualizada antes do lançamento dessa versão, e a data no topo mudará. O histórico desta página é público no repositório.
