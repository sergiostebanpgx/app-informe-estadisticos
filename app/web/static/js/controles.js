/**
 * Controles personalizados: selector desplegable, calendario y selector de archivo.
 * Adaptado de ReserGo (C:\sergiostebanpgx\resergo\assets\js\controles.js).
 *
 * Mejora progresiva: el <select>, el <input type="date"> y el <input type="file"> nativos
 * se quedan en el formulario (ocultos) y son los que guardan el valor. Encima se dibuja un
 * control con la identidad visual del sistema que escribe en el nativo y dispara sus
 * eventos "input" y "change", así el resto del código no nota la diferencia.
 *
 * Como esta interfaz se dibuja dinámicamente, un MutationObserver mejora cada control nuevo.
 * Si otro script cambia el valor por código, debe avisar con:
 *   campo.dispatchEvent(new Event('selector:sync'))
 * Para conservar un control nativo: atributo data-nativo.
 */
(function () {
    'use strict';

    const MESES = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];
    const MESES_CORTOS = ['ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sep', 'oct', 'nov', 'dic'];
    const DIAS = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];
    const DIAS_CORTOS = ['dom', 'lun', 'mar', 'mié', 'jue', 'vie', 'sáb'];
    const CABECERA_SEMANA = ['lu', 'ma', 'mi', 'ju', 'vi', 'sá', 'do'];

    const SVG = (trazos, clase = 'icono') =>
        `<svg class="${clase}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${trazos}</svg>`;
    const ICONO_FLECHA = SVG('<polyline points="6 9 12 15 18 9"/>', 'icono control__flecha');
    const ICONO_CHECK = SVG('<polyline points="20 6 9 17 4 12"/>', 'icono selector__check');
    const ICONO_CALENDARIO = SVG('<rect x="3" y="4" width="18" height="18" rx="2"/><line x1="16" y1="2" x2="16" y2="6"/><line x1="8" y1="2" x2="8" y2="6"/><line x1="3" y1="10" x2="21" y2="10"/>');
    const ICONO_IZQ = SVG('<polyline points="15 18 9 12 15 6"/>');
    const ICONO_DER = SVG('<polyline points="9 18 15 12 9 6"/>');
    const ICONO_SUBIR = SVG('<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/>', 'icono archivo__icono');
    const ICONO_HOJA = SVG('<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><polyline points="14 2 14 8 20 8"/><line x1="8" y1="13" x2="16" y2="13"/><line x1="8" y1="17" x2="16" y2="17"/><line x1="12" y1="11" x2="12" y2="19"/>', 'icono archivo__icono');
    const ICONO_CERRAR = SVG('<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>');

    let contador = 0;
    let abierto = null;     // { raiz, cerrar }

    // Clic fuera de un control abierto lo cierra
    document.addEventListener('pointerdown', (e) => {
        if (abierto && !abierto.raiz.contains(e.target)) abierto.cerrar(false);
    });
    window.addEventListener('resize', () => { if (abierto) abierto.cerrar(false); });

    /** Coloca el panel debajo (o encima si no cabe) y dentro de la ventana en pantallas angostas. */
    function posicionar(raiz, panel) {
        const margen = 8;
        const ancho = window.innerWidth;
        raiz.classList.remove('es-arriba', 'es-derecha');
        panel.style.left = panel.style.right = '';
        const base = raiz.getBoundingClientRect();
        const izquierda = () => base.left + panel.offsetLeft;

        if (izquierda() + panel.offsetWidth > ancho - margen) raiz.classList.add('es-derecha');
        if (izquierda() < margen || izquierda() + panel.offsetWidth > ancho - margen) {
            raiz.classList.remove('es-derecha');
            const deseada = Math.max(margen, Math.min(base.left, ancho - margen - panel.offsetWidth));
            panel.style.left = `${deseada - base.left}px`;
            panel.style.right = 'auto';
        }
        const abajo = base.top + panel.offsetTop + panel.offsetHeight;
        if (abajo > window.innerHeight - margen && base.top - panel.offsetHeight - margen > 0) raiz.classList.add('es-arriba');
    }

    /** Asocia la etiqueta del campo (label[for] o el label hermano dentro de .campo) al nuevo control. */
    function vincularEtiqueta(nativo, control) {
        let etiqueta = nativo.id ? document.querySelector(`label[for="${nativo.id}"]`) : null;
        if (!etiqueta) {
            const campo = nativo.closest('.campo');
            etiqueta = campo ? campo.querySelector(':scope > label') : null;
        }
        if (!etiqueta) return;
        etiqueta.id = etiqueta.id || `${control.id}-etiqueta`;
        etiqueta.htmlFor = control.id;
        control.setAttribute('aria-labelledby', `${etiqueta.id} ${control.id}`);
    }

    function ocultarNativo(nativo, clase) {
        nativo.classList.add(clase);
        nativo.tabIndex = -1;
        nativo.setAttribute('aria-hidden', 'true');
    }

    const sinTildes = (t) => t.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();

    // ======================================================================
    // Selector desplegable
    // ======================================================================
    function mejorarSelect(select) {
        const id = `selector-${++contador}`;
        const raiz = document.createElement('div');
        raiz.className = 'selector';
        select.parentNode.insertBefore(raiz, select);
        raiz.appendChild(select);
        ocultarNativo(select, 'selector__nativo');

        const boton = document.createElement('button');
        boton.type = 'button';
        boton.id = id;
        boton.className = 'control__boton selector__boton';
        boton.setAttribute('aria-haspopup', 'listbox');
        boton.setAttribute('aria-expanded', 'false');
        boton.innerHTML = `<span class="selector__valor"></span>${ICONO_FLECHA}`;
        const valor = boton.firstElementChild;

        const lista = document.createElement('ul');
        lista.className = 'control__panel selector__lista';
        lista.id = `${id}-lista`;
        lista.setAttribute('role', 'listbox');
        lista.hidden = true;

        raiz.append(boton, lista);
        vincularEtiqueta(select, boton);
        boton.setAttribute('aria-controls', lista.id);
        select._control = boton;

        let activo = -1;
        let busqueda = '';
        let temporizador;

        const texto = (opcion) => {
            const t = opcion ? opcion.text.trim() : '';
            return t === '—' || t === '— seleccione —' ? '' : t;
        };

        function pintarValor() {
            const opcion = select.options[select.selectedIndex];
            const vacio = !opcion || opcion.value === '';
            valor.textContent = vacio ? (select.dataset.placeholder || 'Seleccione…') : texto(opcion);
            boton.classList.toggle('es-vacio', vacio);
            boton.disabled = select.disabled;
        }

        function construir() {
            lista.replaceChildren(...[...select.options].map((opcion, i) => {
                const li = document.createElement('li');
                li.id = `${id}-op-${i}`;
                li.setAttribute('role', 'option');
                li.setAttribute('aria-selected', String(i === select.selectedIndex));
                if (opcion.disabled) li.setAttribute('aria-disabled', 'true');
                const span = document.createElement('span');
                const fuerte = document.createElement('strong');
                fuerte.textContent = opcion.value === '' ? 'Sin selección' : texto(opcion);
                if (opcion.value === '') li.classList.add('es-ninguna');
                span.append(fuerte);
                li.append(span);
                li.insertAdjacentHTML('beforeend', ICONO_CHECK);
                li.addEventListener('click', () => elegir(i));
                li.addEventListener('pointermove', () => { if (activo !== i) marcar(i, false); });
                return li;
            }));
        }

        function marcar(i, desplazar = true) {
            activo = i;
            [...lista.children].forEach((li, j) => li.classList.toggle('es-activo', j === i));
            const li = lista.children[i];
            if (li) {
                boton.setAttribute('aria-activedescendant', li.id);
                if (desplazar) li.scrollIntoView({ block: 'nearest' });
            }
        }

        function siguienteHabilitada(desde, paso) {
            const total = select.options.length;
            for (let i = desde + paso; i >= 0 && i < total; i += paso) {
                if (!select.options[i].disabled) return i;
            }
            return desde;
        }

        function abrir() {
            if (abierto) abierto.cerrar(false);
            construir();
            lista.hidden = false;
            raiz.classList.add('es-abierto');
            boton.setAttribute('aria-expanded', 'true');
            posicionar(raiz, lista);
            marcar(Math.max(0, select.selectedIndex));
            abierto = { raiz, cerrar };
        }

        function cerrar(enfocar = true) {
            lista.hidden = true;
            raiz.classList.remove('es-abierto');
            boton.setAttribute('aria-expanded', 'false');
            boton.removeAttribute('aria-activedescendant');
            if (abierto && abierto.raiz === raiz) abierto = null;
            if (enfocar) boton.focus();
        }

        function elegir(i) {
            const opcion = select.options[i];
            if (!opcion || opcion.disabled) return;
            const cambio = select.selectedIndex !== i;
            select.selectedIndex = i;
            pintarValor();
            if (!lista.hidden) cerrar();
            if (cambio) {
                select.dispatchEvent(new Event('input', { bubbles: true }));
                select.dispatchEvent(new Event('change', { bubbles: true }));
            }
        }

        function buscarPorTexto(tecla) {
            clearTimeout(temporizador);
            busqueda += sinTildes(tecla);
            temporizador = setTimeout(() => { busqueda = ''; }, 600);
            const opciones = [...select.options];
            const inicio = Math.max(activo, select.selectedIndex, 0);
            const orden = [...opciones.slice(inicio + (busqueda.length === 1 ? 1 : 0)), ...opciones.slice(0, inicio + 1)];
            const encontrada = orden.find((o) => !o.disabled && sinTildes(o.text.trim()).startsWith(busqueda));
            if (!encontrada) return;
            const i = opciones.indexOf(encontrada);
            lista.hidden ? elegir(i) : marcar(i);
        }

        boton.addEventListener('click', () => (lista.hidden ? abrir() : cerrar()));
        boton.addEventListener('keydown', (e) => {
            const cerrado = lista.hidden;
            switch (e.key) {
                case 'ArrowDown':
                case 'ArrowUp':
                    e.preventDefault();
                    if (cerrado) { abrir(); return; }
                    marcar(siguienteHabilitada(activo, e.key === 'ArrowDown' ? 1 : -1));
                    return;
                case 'Home':
                case 'End':
                    if (cerrado) return;
                    e.preventDefault();
                    marcar(e.key === 'Home' ? siguienteHabilitada(-1, 1) : siguienteHabilitada(select.options.length, -1));
                    return;
                case 'Enter':
                case ' ':
                    e.preventDefault();
                    if (cerrado) abrir(); else elegir(activo);
                    return;
                case 'Escape':
                    if (!cerrado) { e.preventDefault(); e.stopPropagation(); cerrar(); }
                    return;
                case 'Tab':
                    if (!cerrado) cerrar(false);
                    return;
                default:
                    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) buscarPorTexto(e.key);
            }
        });

        select.addEventListener('change', pintarValor);
        select.addEventListener('selector:sync', pintarValor);
        pintarValor();
    }

    // ======================================================================
    // Calendario
    // ======================================================================
    const aISO = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const deISO = (t) => {
        if (!/^\d{4}-\d{2}-\d{2}$/.test(t || '')) return null;
        const [a, m, d] = t.split('-').map(Number);
        const f = new Date(a, m - 1, d);
        return f.getMonth() === m - 1 ? f : null;
    };
    const sumarDias = (d, n) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
    const sumarMeses = (d, n) => {
        const f = new Date(d.getFullYear(), d.getMonth() + n, 1);
        const ultimo = new Date(f.getFullYear(), f.getMonth() + 1, 0).getDate();
        return new Date(f.getFullYear(), f.getMonth(), Math.min(d.getDate(), ultimo));
    };

    function mejorarFecha(input) {
        const id = `fecha-${++contador}`;
        const raiz = document.createElement('div');
        raiz.className = 'fecha';
        input.parentNode.insertBefore(raiz, input);
        raiz.appendChild(input);
        ocultarNativo(input, 'fecha__nativo');

        const requerido = input.required;
        const marcador = input.dataset.placeholder || 'Elegir fecha';

        const boton = document.createElement('button');
        boton.type = 'button';
        boton.id = id;
        boton.className = 'control__boton fecha__boton';
        boton.setAttribute('aria-haspopup', 'dialog');
        boton.setAttribute('aria-expanded', 'false');
        boton.innerHTML = `${ICONO_CALENDARIO}<span class="fecha__valor"></span>`;
        const valor = boton.lastElementChild;

        const panel = document.createElement('div');
        panel.className = 'control__panel calendario';
        panel.id = `${id}-panel`;
        panel.setAttribute('role', 'dialog');
        panel.setAttribute('aria-label', 'Elegir fecha');
        panel.hidden = true;
        panel.innerHTML = `
            <div class="calendario__cabecera">
                <button type="button" class="calendario__nav" data-mes="-1" aria-label="Mes anterior">${ICONO_IZQ}</button>
                <p class="calendario__titulo" aria-live="polite"></p>
                <button type="button" class="calendario__nav" data-mes="1" aria-label="Mes siguiente">${ICONO_DER}</button>
            </div>
            <div class="calendario__semana" aria-hidden="true">${CABECERA_SEMANA.map((d) => `<span>${d}</span>`).join('')}</div>
            <div class="calendario__dias" role="grid"></div>
            <div class="calendario__pie">
                <button type="button" class="calendario__accion" data-accion="hoy">Hoy</button>
                ${requerido ? '' : '<button type="button" class="calendario__accion" data-accion="borrar">Borrar</button>'}
            </div>`;
        const titulo = panel.querySelector('.calendario__titulo');
        const rejilla = panel.querySelector('.calendario__dias');

        raiz.append(boton, panel);
        vincularEtiqueta(input, boton);
        boton.setAttribute('aria-controls', panel.id);
        input._control = boton;

        let vista = null;
        let foco = null;

        const limite = (atributo) => deISO(input.getAttribute(atributo));
        const permitido = (d) => {
            const min = limite('min');
            const max = limite('max');
            return (!min || d >= min) && (!max || d <= max);
        };

        // Fecha visible en el formato del formulario oficial: DD-MM-AAAA
        function pintarValor() {
            const d = deISO(input.value);
            valor.innerHTML = '';
            if (d) {
                const dd = String(d.getDate()).padStart(2, '0');
                const mm = String(d.getMonth() + 1).padStart(2, '0');
                valor.textContent = `${dd}-${mm}-${d.getFullYear()} `;
                const small = document.createElement('small');
                small.textContent = `${DIAS_CORTOS[d.getDay()]}, ${d.getDate()} ${MESES_CORTOS[d.getMonth()]}`;
                valor.append(small);
            } else {
                valor.textContent = marcador;
            }
            boton.classList.toggle('es-vacio', !d);
            boton.disabled = input.disabled || input.readOnly;
        }

        function dibujar() {
            titulo.textContent = `${MESES[vista.getMonth()]} ${vista.getFullYear()}`;
            const hoy = aISO(new Date());
            const elegido = input.value;
            const desfase = (vista.getDay() + 6) % 7;          // la semana empieza el lunes
            const primero = sumarDias(vista, -desfase);

            rejilla.replaceChildren();
            for (let semana = 0; semana < 6; semana++) {
                const fila = document.createElement('div');
                fila.className = 'calendario__fila';
                fila.setAttribute('role', 'row');
                for (let dia = 0; dia < 7; dia++) {
                    const d = sumarDias(primero, semana * 7 + dia);
                    const iso = aISO(d);
                    const b = document.createElement('button');
                    b.type = 'button';
                    b.className = 'calendario__dia';
                    b.setAttribute('role', 'gridcell');
                    b.dataset.fecha = iso;
                    b.textContent = d.getDate();
                    b.tabIndex = iso === aISO(foco) ? 0 : -1;
                    b.setAttribute('aria-label', `${DIAS[d.getDay()]} ${d.getDate()} de ${MESES[d.getMonth()]} de ${d.getFullYear()}`);
                    if (d.getMonth() !== vista.getMonth()) b.classList.add('es-otro-mes');
                    if (iso === hoy) { b.classList.add('es-hoy'); b.setAttribute('aria-current', 'date'); }
                    if (iso === elegido) { b.classList.add('es-elegido'); b.setAttribute('aria-selected', 'true'); }
                    if (!permitido(d)) { b.setAttribute('aria-disabled', 'true'); b.classList.add('es-bloqueado'); }
                    fila.append(b);
                }
                rejilla.append(fila);
            }
            panel.querySelector('[data-accion="hoy"]').disabled = !permitido(new Date(new Date().setHours(0, 0, 0, 0)));
        }

        function moverFoco(nuevo) {
            foco = nuevo;
            if (foco.getMonth() !== vista.getMonth() || foco.getFullYear() !== vista.getFullYear()) {
                vista = new Date(foco.getFullYear(), foco.getMonth(), 1);
            }
            dibujar();
            const b = rejilla.querySelector(`[data-fecha="${aISO(foco)}"]`);
            if (b) b.focus();
        }

        function abrir() {
            if (abierto) abierto.cerrar(false);
            const hoy = new Date(new Date().setHours(0, 0, 0, 0));
            // Sin fecha elegida, el calendario abre en el mes del período (data-mes-inicial = AAAA-MM)
            const inicial = input.dataset.mesInicial ? deISO(`${input.dataset.mesInicial}-01`) : null;
            foco = deISO(input.value) || inicial || hoy;
            vista = new Date(foco.getFullYear(), foco.getMonth(), 1);
            dibujar();
            panel.hidden = false;
            raiz.classList.add('es-abierto');
            boton.setAttribute('aria-expanded', 'true');
            posicionar(raiz, panel);
            const b = rejilla.querySelector('[tabindex="0"]');
            if (b) b.focus();
            abierto = { raiz, cerrar };
        }

        function cerrar(enfocar = true) {
            panel.hidden = true;
            raiz.classList.remove('es-abierto');
            boton.setAttribute('aria-expanded', 'false');
            if (abierto && abierto.raiz === raiz) abierto = null;
            if (enfocar) boton.focus();
        }

        function elegir(iso) {
            const cambio = input.value !== iso;
            input.value = iso;
            pintarValor();
            cerrar();
            if (cambio) {
                input.dispatchEvent(new Event('input', { bubbles: true }));
                input.dispatchEvent(new Event('change', { bubbles: true }));
            }
        }

        boton.addEventListener('click', () => (panel.hidden ? abrir() : cerrar()));
        boton.addEventListener('keydown', (e) => {
            if (e.key === 'ArrowDown' && panel.hidden) { e.preventDefault(); abrir(); }
        });

        panel.addEventListener('click', (e) => {
            const dia = e.target.closest('.calendario__dia');
            if (dia) { if (!dia.hasAttribute('aria-disabled')) elegir(dia.dataset.fecha); return; }
            const nav = e.target.closest('[data-mes]');
            if (nav) {
                vista = sumarMeses(vista, Number(nav.dataset.mes));
                foco = new Date(vista);
                dibujar();
                return;
            }
            const accion = e.target.closest('[data-accion]');
            if (accion && accion.dataset.accion === 'hoy') elegir(aISO(new Date()));
            if (accion && accion.dataset.accion === 'borrar') elegir('');
        });

        panel.addEventListener('keydown', (e) => {
            if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); cerrar(); return; }
            if (e.key === 'Tab') {
                const enfocables = [...panel.querySelectorAll('button:not([disabled])')].filter((b) => b.tabIndex !== -1);
                const primero = enfocables[0];
                const ultimo = enfocables[enfocables.length - 1];
                if (e.shiftKey && document.activeElement === primero) { e.preventDefault(); ultimo.focus(); }
                else if (!e.shiftKey && document.activeElement === ultimo) { e.preventDefault(); primero.focus(); }
                return;
            }
            if (!e.target.classList.contains('calendario__dia')) return;
            const pasos = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };
            if (pasos[e.key]) { e.preventDefault(); moverFoco(sumarDias(foco, pasos[e.key])); }
            else if (e.key === 'Home') { e.preventDefault(); moverFoco(sumarDias(foco, -((foco.getDay() + 6) % 7))); }
            else if (e.key === 'End') { e.preventDefault(); moverFoco(sumarDias(foco, 6 - ((foco.getDay() + 6) % 7))); }
            else if (e.key === 'PageUp' || e.key === 'PageDown') {
                e.preventDefault();
                moverFoco(sumarMeses(foco, (e.key === 'PageUp' ? -1 : 1) * (e.shiftKey ? 12 : 1)));
            }
        });

        input.addEventListener('change', pintarValor);
        input.addEventListener('selector:sync', pintarValor);
        pintarValor();
    }

    // ======================================================================
    // Selector de archivo (zona para arrastrar y soltar)
    // ======================================================================
    function mejorarArchivo(input) {
        const id = `archivo-${++contador}`;
        const raiz = document.createElement('div');
        raiz.className = 'archivo';
        input.parentNode.insertBefore(raiz, input);
        raiz.appendChild(input);
        ocultarNativo(input, 'archivo__nativo');

        const zona = document.createElement('button');
        zona.type = 'button';
        zona.id = id;
        zona.className = 'archivo__zona';
        raiz.append(zona);
        vincularEtiqueta(input, zona);

        const tipos = (input.accept || '').replace(/\./g, '').toUpperCase() || 'cualquier tipo';

        function pintar() {
            const f = input.files && input.files[0];
            raiz.classList.toggle('es-cargado', !!f);
            if (f) {
                const kb = f.size / 1024;
                const tam = kb > 1024 ? `${(kb / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(kb))} KB`;
                zona.innerHTML = `${ICONO_HOJA}<span class="archivo__texto"><strong></strong><small>${tam} · clic para cambiar</small></span>
                    <span class="archivo__quitar" role="button" tabindex="0" aria-label="Quitar archivo">${ICONO_CERRAR}</span>`;
                zona.querySelector('strong').textContent = f.name;
            } else {
                zona.innerHTML = `${ICONO_SUBIR}<span class="archivo__texto"><strong>Seleccionar archivo</strong><small>o arrástrelo aquí · ${tipos}</small></span>`;
            }
        }

        function quitar() {
            input.value = '';
            input.dispatchEvent(new Event('change', { bubbles: true }));
        }

        zona.addEventListener('click', (e) => {
            if (e.target.closest('.archivo__quitar')) { e.preventDefault(); quitar(); return; }
            input.click();
        });
        zona.addEventListener('keydown', (e) => {
            if ((e.key === 'Delete' || e.key === 'Backspace') && input.files.length) { e.preventDefault(); quitar(); }
        });
        ['dragenter', 'dragover'].forEach((ev) => zona.addEventListener(ev, (e) => { e.preventDefault(); raiz.classList.add('es-arrastrando'); }));
        ['dragleave', 'dragend', 'drop'].forEach((ev) => zona.addEventListener(ev, () => raiz.classList.toggle('es-arrastrando', false)));
        zona.addEventListener('drop', (e) => {
            e.preventDefault();
            const f = e.dataTransfer.files[0];
            if (!f) return;
            const permitidos = (input.accept || '').split(',').map((t) => t.trim().toLowerCase()).filter(Boolean);
            if (permitidos.length && !permitidos.some((t) => f.name.toLowerCase().endsWith(t))) {
                raiz.classList.add('es-rechazado');
                setTimeout(() => raiz.classList.toggle('es-rechazado', false), 1200);
                return;
            }
            const dt = new DataTransfer();
            dt.items.add(f);
            input.files = dt.files;
            input.dispatchEvent(new Event('change', { bubbles: true }));
        });
        input.addEventListener('change', pintar);
        pintar();
    }

    // ======================================================================
    // Mejora automática de todo control nuevo
    // ======================================================================
    function mejorar(raiz) {
        if (!raiz.querySelectorAll) return;
        raiz.querySelectorAll('select:not([data-nativo]):not([multiple]):not(.selector__nativo)').forEach(mejorarSelect);
        raiz.querySelectorAll('input[type="date"]:not([data-nativo]):not(.fecha__nativo)').forEach(mejorarFecha);
        raiz.querySelectorAll('input[type="file"]:not([data-nativo]):not(.archivo__nativo)').forEach(mejorarArchivo);
    }

    new MutationObserver((cambios) => {
        for (const c of cambios) c.addedNodes.forEach((n) => { if (n.nodeType === 1) mejorar(n.parentNode || n); });
    }).observe(document.body, { childList: true, subtree: true });
    mejorar(document);

    window.Controles = { mejorar };
})();
