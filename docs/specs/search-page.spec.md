# Search Page - Technical Specification

**Version**: 1.0
**Created**: 2025-10-18
**Status**: Draft

---

## Table of Contents
1. [Overview](#overview)
2. [Design Philosophy](#design-philosophy)
3. [Color Palette & Typography](#color-palette--typography)
4. [Layout & UI Components](#layout--ui-components)
5. [User Interactions](#user-interactions)
6. [API Integration](#api-integration)
7. [Technical Implementation](#technical-implementation)
8. [File Structure](#file-structure)
9. [Accessibility](#accessibility)
10. [Performance Considerations](#performance-considerations)

---

## Overview

### Objective
Create a clean, professional search interface for semantic file search with real-time results, content preview, and advanced filtering capabilities.

### Key Features
- **Google-inspired layout**: Centered search box with results below
- **Real-time search**: Debounced as-you-type search (300ms delay)
- **Content preview**: Display file snippets in results
- **Advanced filters**: Extension, date range, path pattern filtering
- **Responsive design**: Mobile-friendly, desktop-optimized
- **Professional aesthetic**: Light mode with blue accent colors

### Architecture Approach
Following **vertical slice architecture**, this feature includes:
- Backend: Static file serving routes
- Frontend: Complete HTML/CSS/JS interface
- Integration: API connection to existing `/search` endpoint

---

## Design Philosophy

### Visual Identity
- **NOT Google-branded**: Distinct professional identity
- **Google layout**: Centered, minimalist, functional
- **Clean & modern**: Balanced contrast, clear hierarchy
- **Professional**: Business-appropriate color scheme

### User Experience Principles
1. **Speed**: Instant feedback, optimistic UI updates
2. **Clarity**: Clear result hierarchy, readable typography
3. **Simplicity**: Progressive disclosure (hide complexity until needed)
4. **Accessibility**: Keyboard navigation, screen reader support

---

## Color Palette & Typography

### Base Colors
```css
--bg-primary: #FAFBFC;        /* Soft off-white background */
--bg-surface: #FFFFFF;         /* Pure white for cards/search box */
--bg-hover: #F8FAFC;           /* Very light gray for hover states */

--text-primary: #1A202C;       /* Deep charcoal (headings, primary text) */
--text-secondary: #718096;     /* Medium gray (metadata, labels) */
--text-tertiary: #A0AEC0;      /* Light gray (placeholders, disabled) */

--border-light: #E2E8F0;       /* Light gray for borders/dividers */
--border-medium: #CBD5E0;      /* Medium gray for inputs */
```

### Blue Accent Spectrum
```css
--blue-primary: #2563EB;       /* Primary actions, focus states */
--blue-hover: #1D4ED8;         /* Hover state for primary blue */
--blue-light: #DBEAFE;         /* Light backgrounds, tags */
--blue-text: #1E40AF;          /* Links, clickable text */
--blue-shadow: rgba(37, 99, 235, 0.1);  /* Subtle shadows on focus */
```

### Semantic Colors
```css
--success: #10B981;            /* Success states, positive feedback */
--warning: #F59E0B;            /* Warnings, caution */
--error: #EF4444;              /* Errors, destructive actions */
--info: #3B82F6;               /* Information, help text */
```

### Component-Specific Colors
```css
--search-shadow: 0 1px 3px rgba(0, 0, 0, 0.1);
--search-shadow-focus: 0 0 0 3px var(--blue-shadow), 0 1px 3px rgba(0, 0, 0, 0.1);
--card-shadow: 0 1px 2px rgba(0, 0, 0, 0.05);
--card-shadow-hover: 0 4px 6px rgba(0, 0, 0, 0.1);
```

### Typography
```css
/* Font Families */
--font-sans: system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', sans-serif;
--font-mono: 'SF Mono', Monaco, 'Cascadia Code', 'Courier New', monospace;

/* Font Sizes */
--text-xs: 0.75rem;     /* 12px - labels, badges */
--text-sm: 0.875rem;    /* 14px - secondary text, metadata */
--text-base: 1rem;      /* 16px - body text, inputs */
--text-lg: 1.125rem;    /* 18px - search input */
--text-xl: 1.25rem;     /* 20px - headings */
--text-2xl: 1.5rem;     /* 24px - page title */

/* Font Weights */
--font-normal: 400;
--font-medium: 500;
--font-semibold: 600;
--font-bold: 700;

/* Line Heights */
--leading-tight: 1.25;
--leading-normal: 1.5;
--leading-relaxed: 1.75;
```

---

## Layout & UI Components

### Overall Layout

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│                    [Logo/Title Area]                        │
│                                                             │
│                  ┌───────────────────────┐                  │
│                  │  🔍  Search files...  │                  │
│                  └───────────────────────┘                  │
│                                                             │
│                  [⚙️ Advanced Filters]                      │
│                                                             │
│  ┌─────────────────────────────────────────────────────┐   │
│  │ 📄 src/main.rs                       Score: 0.95    │   │
│  │ Modified: 2025-10-18  •  2.3 KB  •  rs             │   │
│  │ "fn main() { ... Application entry point ..."       │   │
│  └─────────────────────────────────────────────────────┘   │
│                                                             │
│  ┌─────────────────────────────────────────────────────┐   │
│  │ 📄 src/api/handlers.rs               Score: 0.89    │   │
│  │ Modified: 2025-10-17  •  5.1 KB  •  rs             │   │
│  │ "pub async fn search(...) { ... Search handler ..." │   │
│  └─────────────────────────────────────────────────────┘   │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### Component Specifications

#### 1. Header/Title Area
```html
<header class="header">
  <h1 class="title">File Indexer</h1>
  <p class="subtitle">Semantic code search powered by AI</p>
</header>
```

**Styling**:
- Centered, top of page
- Title: `--text-2xl`, `--font-semibold`, `--text-primary`
- Subtitle: `--text-base`, `--text-secondary`
- Margin bottom: 3rem (48px)

---

#### 2. Search Box
```html
<div class="search-container">
  <div class="search-box">
    <svg class="search-icon"><!-- Magnifying glass SVG --></svg>
    <input
      type="text"
      class="search-input"
      placeholder="Search files..."
      aria-label="Search files"
      autocomplete="off"
    />
    <button class="clear-button" aria-label="Clear search">
      <svg><!-- X icon --></svg>
    </button>
  </div>
</div>
```

**Styling**:
- Width: 100% (max-width: 600px on desktop)
- Height: 48px
- Background: `--bg-surface`
- Border: 1px solid `--border-medium`
- Border radius: 24px (fully rounded)
- Box shadow: `--search-shadow`
- Padding: 0 16px

**States**:
- **Default**: Gray border, subtle shadow
- **Focus**: Blue border (`--blue-primary`), blue shadow (`--search-shadow-focus`)
- **Hover**: Slightly darker border
- **Typing**: Show clear button (X icon)

**Icon Specifications**:
- Search icon (left): 20px, `--text-secondary`
- Clear button (right): Only visible when input has text, 16px

---

#### 3. Advanced Filters (Collapsible)
```html
<div class="filters-container">
  <button class="filters-toggle">
    <span>Advanced Filters</span>
    <svg class="chevron"><!-- Down arrow --></svg>
  </button>

  <div class="filters-panel" hidden>
    <div class="filter-group">
      <label>File Extensions</label>
      <input type="text" placeholder="rs, py, js" />
    </div>

    <div class="filter-group">
      <label>Modified After</label>
      <input type="date" />
    </div>

    <div class="filter-group">
      <label>Path Pattern</label>
      <input type="text" placeholder="*/src/*" />
    </div>

    <div class="filter-actions">
      <button class="btn-secondary">Clear Filters</button>
      <button class="btn-primary">Apply</button>
    </div>
  </div>
</div>
```

**Styling**:
- Toggle button: Text link style, `--blue-text`, centered below search
- Panel: Slide down animation (200ms ease-out)
- Background: `--bg-surface`, with border and shadow
- Filter groups: 16px spacing between
- Labels: `--text-sm`, `--font-medium`, `--text-secondary`
- Inputs: Standard text input styling

---

#### 4. Results Container
```html
<div class="results-container">
  <!-- Loading State -->
  <div class="loading-state">
    <div class="spinner"></div>
    <p>Searching...</p>
  </div>

  <!-- Empty State -->
  <div class="empty-state">
    <svg class="empty-icon"><!-- Search illustration --></svg>
    <p>No results found</p>
    <p class="text-secondary">Try different keywords or filters</p>
  </div>

  <!-- Results List -->
  <div class="results-list">
    <!-- Result items go here -->
  </div>

  <!-- Results Count -->
  <div class="results-count">
    Showing <strong>10</strong> of <strong>42</strong> results
  </div>
</div>
```

**Styling**:
- Max width: 800px
- Centered on page
- Margin top: 2rem below search/filters

---

#### 5. Result Item Card
```html
<article class="result-card">
  <div class="result-header">
    <div class="result-title-row">
      <svg class="file-icon"><!-- Document icon --></svg>
      <h3 class="result-path">src/api/handlers.rs</h3>
      <span class="result-score">0.89</span>
    </div>
  </div>

  <div class="result-meta">
    <span class="meta-item">
      <svg class="meta-icon"><!-- Calendar icon --></svg>
      Modified: Oct 18, 2025
    </span>
    <span class="meta-divider">•</span>
    <span class="meta-item">
      <svg class="meta-icon"><!-- File size icon --></svg>
      5.1 KB
    </span>
    <span class="meta-divider">•</span>
    <span class="file-ext-tag">rs</span>
  </div>

  <div class="result-preview">
    <code>pub async fn search(...) {
    let query_vector = embedder.generate_embedding(&request.query).await?;
    ...</code>
  </div>
</article>
```

**Styling**:
- Background: `--bg-surface`
- Border: 1px solid `--border-light`
- Border radius: 8px
- Padding: 16px
- Margin bottom: 12px
- Box shadow: `--card-shadow`
- Transition: all 200ms ease

**States**:
- **Hover**:
  - Background: `--bg-hover`
  - Box shadow: `--card-shadow-hover`
  - Cursor: pointer
  - Transform: translateY(-2px)

**Sub-components**:

**Result Path**:
- Font: `--font-mono`
- Size: `--text-base`
- Weight: `--font-semibold`
- Color: `--text-primary`
- Truncate with ellipsis if too long

**Score Badge**:
- Background: `--blue-primary`
- Color: white
- Padding: 4px 12px
- Border radius: 12px (pill shape)
- Font size: `--text-sm`
- Font weight: `--font-semibold`

**Metadata Row**:
- Font size: `--text-sm`
- Color: `--text-secondary`
- Flex layout, aligned left
- Dividers: `--text-tertiary`

**File Extension Tag**:
- Background: `--blue-light`
- Color: `--blue-text`
- Padding: 2px 8px
- Border radius: 4px
- Font size: `--text-xs`
- Font weight: `--font-medium`
- Uppercase

**Content Preview**:
- Font: `--font-mono`
- Size: `--text-sm`
- Color: `--text-secondary`
- Background: `--bg-hover`
- Padding: 12px
- Border radius: 4px
- Max height: 100px
- Overflow: hidden
- Text overflow: ellipsis
- White-space: pre-wrap
- Line clamp: 4 lines

---

#### 6. Loading State
```html
<div class="loading-state">
  <div class="spinner"></div>
  <p>Searching files...</p>
</div>
```

**Spinner**:
- Size: 40px
- Border: 3px solid `--border-light`
- Border-top: 3px solid `--blue-primary`
- Border radius: 50%
- Animation: spin 0.8s linear infinite

---

#### 7. Error State
```html
<div class="error-state">
  <svg class="error-icon"><!-- Alert triangle --></svg>
  <h3>Search Error</h3>
  <p class="error-message">Unable to connect to search service</p>
  <button class="btn-primary">Retry</button>
</div>
```

**Styling**:
- Centered layout
- Error icon: `--error` color, 48px
- Error message: `--text-secondary`, `--text-sm`

---

## User Interactions

### Search Flow

#### 1. Initial Page Load
- Empty search box with placeholder
- No results displayed
- Optional: Show recent searches or example queries
- Focus automatically on search input

#### 2. User Starts Typing
```
User types "authentication" →
├─ After 300ms delay (debounce) →
├─ Show loading spinner in results area →
├─ API call to /search endpoint →
├─ Display results (or empty state) →
└─ Show result count
```

**Debounce Logic**:
```javascript
let searchTimeout;
searchInput.addEventListener('input', (e) => {
  clearTimeout(searchTimeout);
  searchTimeout = setTimeout(() => {
    performSearch(e.target.value);
  }, 300);
});
```

#### 3. Displaying Results
- Fade in animation (200ms)
- Show top 10 results initially
- Display count: "Showing 10 of 42 results"
- Each result card animates in with slight delay (stagger effect)

#### 4. User Interactions with Results
- **Hover**: Card elevates, changes background
- **Click**: Open file (future: could show modal with full preview)
- **Keyboard**: Arrow keys to navigate, Enter to open

#### 5. Clearing Search
- Click X button in search box
- Clear input and hide results
- Return to initial state

#### 6. Advanced Filters
- Click "Advanced Filters" to expand panel
- Slide down animation
- Apply filters updates search automatically
- Filter badges shown above results when active

---

### Keyboard Shortcuts

| Key | Action |
|-----|--------|
| `/` | Focus search box |
| `Escape` | Clear search, blur input |
| `↓` | Navigate to next result |
| `↑` | Navigate to previous result |
| `Enter` | Open selected result |
| `Tab` | Navigate through filter inputs |

---

### Responsive Behavior

#### Desktop (≥ 768px)
- Search box: max-width 600px, centered
- Results: max-width 800px, centered
- Filters: 3-column grid layout
- Generous whitespace

#### Tablet (≥ 480px, < 768px)
- Search box: 90% width
- Results: 95% width
- Filters: 2-column grid layout
- Reduced spacing

#### Mobile (< 480px)
- Search box: 100% width, square corners
- Results: 100% width
- Filters: Single column stack
- Compact padding
- Sticky search bar on scroll

---

## API Integration

### Endpoint
```
POST /search
Content-Type: application/json
```

### Request Format
```json
{
  "query": "authentication implementation",
  "limit": 10,
  "filters": {
    "file_extension": ["rs", "py"],
    "modified_after": "2025-01-01T00:00:00Z",
    "path_pattern": "*/src/*"
  },
  "include_binary": false
}
```

### Response Format
```json
{
  "results": [
    {
      "score": 0.89,
      "metadata": {
        "absolute_path": "/home/user/project/src/api/handlers.rs",
        "relative_path": "src/api/handlers.rs",
        "file_name": "handlers.rs",
        "file_extension": "rs",
        "file_size_bytes": 5243,
        "created_at": "2025-10-15T10:00:00Z",
        "modified_at": "2025-10-18T14:30:00Z",
        "is_binary": false,
        "line_count": 142,
        "last_indexed_at": "2025-10-18T15:00:00Z"
      },
      "content_preview": "pub async fn search(...) {\n    let query_vector = ..."
    }
  ],
  "total": 42,
  "query_time_ms": 45
}
```

### Error Handling
```json
{
  "error": "Embedding generation failed",
  "message": "Unable to connect to Ollama service",
  "code": "EMBEDDING_ERROR"
}
```

**Frontend Error Handling**:
1. Network errors → Show error state with retry button
2. Empty results → Show empty state with suggestions
3. Timeout → Show warning, suggest simplifying query
4. Invalid query → Show validation message inline

---

### JavaScript API Client

```javascript
class SearchAPI {
  constructor(baseURL = '') {
    this.baseURL = baseURL;
  }

  async search(query, filters = {}, limit = 10) {
    const response = await fetch(`${this.baseURL}/search`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        query,
        limit,
        filters,
        include_binary: false,
      }),
    });

    if (!response.ok) {
      throw new Error(`Search failed: ${response.statusText}`);
    }

    return await response.json();
  }
}
```

---

## Technical Implementation

### Technology Stack
- **HTML5**: Semantic markup
- **CSS3**: Modern layout (Grid, Flexbox), animations
- **Vanilla JavaScript (ES6+)**: No frameworks, native modules
- **SVG Icons**: Inline SVG for icons (lightweight, styleable)

### File Organization

```
/home/owner/repo/file-indexer/
├── static/
│   ├── index.html           # Main search page
│   ├── css/
│   │   ├── reset.css        # CSS reset/normalize
│   │   ├── variables.css    # CSS custom properties
│   │   ├── layout.css       # Page layout, grid system
│   │   ├── components.css   # Component styles
│   │   └── animations.css   # Transitions, keyframes
│   ├── js/
│   │   ├── api.js           # API client class
│   │   ├── search.js        # Search logic, debouncing
│   │   ├── ui.js            # UI updates, rendering
│   │   └── utils.js         # Helper functions
│   └── assets/
│       └── icons.svg        # SVG sprite sheet
└── src/
    └── api/
        └── routes.rs        # Add static file serving
```

---

### Backend Changes (Vertical Slice)

#### Update `Cargo.toml`
```toml
[dependencies]
tower-http = { version = "0.5", features = ["fs"] }
```

#### Update `src/api/routes.rs`

```rust
use tower_http::services::ServeDir;

pub fn create_router(state: AppState) -> Router {
    Router::new()
        // Serve index.html at root
        .route("/", get(serve_index))

        // Existing API routes
        .route("/search", post(search))
        .route("/search/metadata", get(search_metadata))
        .route("/index", post(start_index))
        .route("/index/status/:job_id", get(get_index_status))
        .route("/index/file", post(index_file))
        .route("/health", get(health_check))
        .route("/stats", get(get_stats))
        .route("/file/:file_id", get(get_file))

        // Serve static files (CSS, JS, assets)
        .nest_service("/static", ServeDir::new("static"))

        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn serve_index() -> impl IntoResponse {
    match tokio::fs::read_to_string("static/index.html").await {
        Ok(content) => Html(content).into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            "index.html not found"
        ).into_response(),
    }
}
```

---

### HTML Structure

```html
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>File Indexer - Semantic Code Search</title>

  <!-- CSS -->
  <link rel="stylesheet" href="/static/css/reset.css">
  <link rel="stylesheet" href="/static/css/variables.css">
  <link rel="stylesheet" href="/static/css/layout.css">
  <link rel="stylesheet" href="/static/css/components.css">
  <link rel="stylesheet" href="/static/css/animations.css">
</head>
<body>
  <div class="app-container">
    <!-- Header -->
    <header class="header">
      <h1 class="title">File Indexer</h1>
      <p class="subtitle">Semantic code search powered by AI</p>
    </header>

    <!-- Search Section -->
    <section class="search-section">
      <div class="search-container">
        <div class="search-box">
          <!-- Search input component -->
        </div>
      </div>

      <div class="filters-container">
        <!-- Advanced filters component -->
      </div>
    </section>

    <!-- Results Section -->
    <section class="results-section">
      <div class="results-container">
        <!-- Dynamic results content -->
      </div>
    </section>
  </div>

  <!-- JavaScript Modules -->
  <script type="module" src="/static/js/api.js"></script>
  <script type="module" src="/static/js/search.js"></script>
  <script type="module" src="/static/js/ui.js"></script>
  <script type="module" src="/static/js/app.js"></script>
</body>
</html>
```

---

### JavaScript Architecture

#### Module: `api.js`
```javascript
export class SearchAPI {
  // API client implementation
}
```

#### Module: `search.js`
```javascript
export class SearchController {
  constructor(api, ui) {
    this.api = api;
    this.ui = ui;
    this.debounceTimer = null;
  }

  debounceSearch(query, delay = 300) {
    clearTimeout(this.debounceTimer);
    this.debounceTimer = setTimeout(() => {
      this.performSearch(query);
    }, delay);
  }

  async performSearch(query) {
    if (!query.trim()) {
      this.ui.clearResults();
      return;
    }

    this.ui.showLoading();

    try {
      const results = await this.api.search(query);
      this.ui.displayResults(results);
    } catch (error) {
      this.ui.showError(error);
    }
  }
}
```

#### Module: `ui.js`
```javascript
export class UIController {
  showLoading() { /* ... */ }
  displayResults(results) { /* ... */ }
  showError(error) { /* ... */ }
  clearResults() { /* ... */ }

  renderResultCard(result) {
    // Create result card HTML
  }

  formatFileSize(bytes) {
    // Format bytes to KB/MB
  }

  formatDate(dateString) {
    // Format ISO date to readable format
  }
}
```

#### Module: `app.js` (Main entry point)
```javascript
import { SearchAPI } from './api.js';
import { SearchController } from './search.js';
import { UIController } from './ui.js';

document.addEventListener('DOMContentLoaded', () => {
  const api = new SearchAPI();
  const ui = new UIController();
  const search = new SearchController(api, ui);

  // Setup event listeners
  const searchInput = document.querySelector('.search-input');
  searchInput.addEventListener('input', (e) => {
    search.debounceSearch(e.target.value);
  });

  // Keyboard shortcuts
  document.addEventListener('keydown', (e) => {
    if (e.key === '/' && document.activeElement !== searchInput) {
      e.preventDefault();
      searchInput.focus();
    }
  });
});
```

---

## Accessibility

### ARIA Labels
```html
<input
  type="text"
  aria-label="Search files"
  aria-describedby="search-hint"
  role="searchbox"
/>

<div id="search-hint" class="sr-only">
  Enter keywords to search through indexed files
</div>

<div role="region" aria-live="polite" aria-label="Search results">
  <!-- Results rendered here -->
</div>
```

### Keyboard Navigation
- All interactive elements keyboard accessible
- Visual focus indicators (outline with `--blue-primary`)
- Tab order follows logical flow
- Skip links for screen readers

### Screen Reader Support
- Semantic HTML (`<article>`, `<section>`, `<nav>`)
- `aria-live` regions for dynamic content
- Descriptive alt text for icons
- Status announcements for loading/errors

### Color Contrast
All text meets WCAG 2.1 AA standards:
- Primary text on background: 12:1 ratio
- Secondary text on background: 7:1 ratio
- Blue text on white: 4.5:1 ratio
- Button text on blue: 4.5:1 ratio

---

## Performance Considerations

### Optimization Strategies

1. **Debouncing**: 300ms delay prevents excessive API calls
2. **Request Cancellation**: Abort previous requests when new search starts
3. **Lazy Loading**: Only load initial 10 results, paginate if needed
4. **CSS Containment**: Use `contain` property for result cards
5. **Virtual Scrolling**: For 100+ results (future enhancement)

### Code Splitting
- Separate CSS files for modularity
- JavaScript modules loaded on-demand
- SVG icons as sprite sheet (single request)

### Caching Strategy
- Cache search results in SessionStorage (5 minute TTL)
- Cache identical queries to prevent duplicate API calls
- Clear cache on page unload

### Loading Performance
```javascript
// Request cancellation
let currentRequest = null;

async performSearch(query) {
  // Cancel previous request
  if (currentRequest) {
    currentRequest.abort();
  }

  currentRequest = new AbortController();

  try {
    const results = await this.api.search(query, {
      signal: currentRequest.signal
    });
    this.ui.displayResults(results);
  } catch (error) {
    if (error.name !== 'AbortError') {
      this.ui.showError(error);
    }
  }
}
```

---

## Future Enhancements

### Phase 2 Features
- **Pagination**: Load more results on scroll
- **Sort Options**: By relevance, date, size, name
- **Result Preview Modal**: Full file content viewer
- **Search History**: Recent searches dropdown
- **Saved Searches**: Bookmark frequently used queries
- **Export Results**: Download results as JSON/CSV
- **Syntax Highlighting**: Code preview with highlight.js
- **Dark Mode Toggle**: User preference with localStorage

### Phase 3 Features
- **Multi-select**: Bulk actions on results
- **File Operations**: Open in editor, copy path
- **Search Suggestions**: Autocomplete based on index
- **Advanced Query Syntax**: Boolean operators, wildcards
- **Result Clustering**: Group by directory/extension
- **Visual File Tree**: Navigate results by folder structure

---

## Testing Strategy

### Manual Testing Checklist
- [ ] Search returns relevant results
- [ ] Debouncing works (no requests until 300ms pause)
- [ ] Loading state displays correctly
- [ ] Empty state shows when no results
- [ ] Error state handles network failures
- [ ] Filters apply correctly
- [ ] Clear button works
- [ ] Keyboard shortcuts functional
- [ ] Responsive on mobile/tablet/desktop
- [ ] Accessible with screen reader
- [ ] Focus states visible
- [ ] All interactive elements keyboard accessible

### Browser Compatibility
- Chrome/Edge: Latest 2 versions
- Firefox: Latest 2 versions
- Safari: Latest 2 versions
- Mobile Safari (iOS): Latest version
- Chrome Android: Latest version

### Performance Benchmarks
- Initial page load: < 1 second
- Search API call: < 500ms (depends on backend)
- UI render (10 results): < 100ms
- Animation smoothness: 60 FPS

---

## Implementation Checklist

### Backend (Vertical Slice)
- [ ] Add `tower-http` dependency to Cargo.toml
- [ ] Add static file serving route in routes.rs
- [ ] Add index.html serving at root path
- [ ] Test static file serving works

### Frontend Structure
- [ ] Create `static/` directory
- [ ] Create `static/css/` subdirectory
- [ ] Create `static/js/` subdirectory
- [ ] Create `static/assets/` subdirectory

### HTML/CSS
- [ ] Create index.html with semantic structure
- [ ] Create reset.css (normalize)
- [ ] Create variables.css (color palette, typography)
- [ ] Create layout.css (page structure, grid)
- [ ] Create components.css (search box, cards, buttons)
- [ ] Create animations.css (transitions, keyframes)

### JavaScript
- [ ] Create api.js (SearchAPI class)
- [ ] Create search.js (SearchController with debouncing)
- [ ] Create ui.js (UIController for rendering)
- [ ] Create utils.js (formatters, helpers)
- [ ] Create app.js (initialization, event binding)

### Testing
- [ ] Test search functionality end-to-end
- [ ] Test all keyboard shortcuts
- [ ] Test responsive design on multiple devices
- [ ] Test accessibility with screen reader
- [ ] Test error handling scenarios

### Documentation
- [ ] Update main README with search page info
- [ ] Document API integration
- [ ] Add screenshots/demo GIF (future)

---

**End of Specification**

**Next Steps**: Implement according to vertical slice architecture - complete backend routes, then frontend files, then integration testing.
